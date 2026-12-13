use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use dprint_core::configuration::*;
use dprint_development::*;
use dprint_plugin_ini::configuration::ConfigurationBuilder;
use dprint_plugin_ini::configuration::resolve_config;
use dprint_plugin_ini::*;
use serde_json::Value;

#[test]
fn test_specs() {
  let global_config = GlobalConfiguration::default();

  run_specs(
    &PathBuf::from("./tests/specs"),
    &ParseSpecOptions {
      default_file_name: "file.ini",
    },
    &RunSpecsOptions {
      fix_failures: false,
      format_twice: true,
    },
    {
      let global_config = global_config.clone();
      Arc::new(move |file_path, file_text, range, spec_config| {
        let spec_config: ConfigKeyMap = serde_json::from_value(spec_config.clone().into()).unwrap();
        let config_result = resolve_config(spec_config, &global_config);
        ensure_no_diagnostics(&config_result.diagnostics);

        match range {
          Some(range) => format_text_range(file_path, file_text, range, &config_result.config),
          None => format_text(file_path, file_text, &config_result.config),
        }
        .map_err(|err| err.into())
      })
    },
    Arc::new(move |_file_path, _file_text, _spec_config| panic!("Plugin does not support dprint-core tracing.")),
  )
}

#[test]
fn should_format_empty_file() {
  let config = ConfigurationBuilder::new().build();
  assert_eq!(format_text(Path::new("file.ini"), "", &config).unwrap(), None);
  assert_eq!(
    format_text(Path::new("file.ini"), "\n\n  \n", &config)
      .unwrap()
      .as_deref(),
    Some("")
  );
}

#[test]
fn should_add_final_newline() {
  let config = ConfigurationBuilder::new().build();
  let result = format_text(Path::new("file.ini"), "[a]\nx=1", &config).unwrap();
  assert_eq!(result.as_deref(), Some("[a]\nx = 1\n"));
}

#[test]
fn should_handle_windows_newlines() {
  let config = ConfigurationBuilder::new().build();
  let result = format_text(Path::new("file.ini"), "[a]\r\nx=1\r\n  more\r\n", &config).unwrap();
  assert_eq!(result.as_deref(), Some("[a]\nx = 1\n  more\n"));
}

#[test]
fn should_keep_windows_newlines_in_auto_mode() {
  let config = ConfigurationBuilder::new().new_line_kind(NewLineKind::Auto).build();
  let result = format_text(Path::new("file.ini"), "[a]\r\nx=1\r\n", &config).unwrap();
  assert_eq!(result.as_deref(), Some("[a]\r\nx = 1\r\n"));
}

#[test]
fn should_write_crlf_newlines() {
  let config = ConfigurationBuilder::new()
    .new_line_kind(NewLineKind::CarriageReturnLineFeed)
    .build();
  let result = format_text(Path::new("file.ini"), "[a]\nx=1\n\n\n[b]\n", &config).unwrap();
  assert_eq!(result.as_deref(), Some("[a]\r\nx = 1\r\n\r\n[b]\r\n"));
}

/// Only spaces and tabs are trimmed, since other whitespace may be part of a value.
#[test]
fn should_keep_unicode_whitespace() {
  let config = ConfigurationBuilder::new().build();
  let text = "[a]\nx = 1\u{a0}\n; hi\u{3000}\n";
  assert_eq!(format_text(Path::new("file.ini"), text, &config).unwrap(), None);
}

#[test]
fn should_keep_carriage_return_within_line() {
  let config = ConfigurationBuilder::new().build();
  let text = "x = a\rb\n";
  assert_eq!(format_text(Path::new("file.ini"), text, &config).unwrap(), None);
}

/// The spec files can't express this since their trailing whitespace is removed.
#[test]
fn should_keep_whitespace_after_backslash() {
  let config = ConfigurationBuilder::new().build();
  // without the whitespace, the backslash would join the next line to this one
  let result = format_text(Path::new("file.ini"), "x=a\\  \ny=2\n", &config).unwrap();
  assert_eq!(result.as_deref(), Some("x = a\\  \ny = 2\n"));
  let result = format_text(Path::new("file.ini"), "x=a\\\ny=2  \n", &config).unwrap();
  assert_eq!(result.as_deref(), Some("x = a\\\ny=2\n"));
}

#[test]
fn should_quickly_format_large_files() {
  let config = ConfigurationBuilder::new().align_entries(true).build();
  let texts = [
    // each comment once looked ahead through the comments after it for a section header
    format!(
      "[a]
x = 1
{}[b]
",
      "; comment
"
      .repeat(50_000)
    ),
    format!(
      "[a]
{}",
      "key   =   value
"
      .repeat(50_000)
    ),
    format!(
      "[a]
key =
{}",
      "    line
"
      .repeat(50_000)
    ),
  ];
  for text in texts {
    let start = std::time::Instant::now();
    format_text(Path::new("file.ini"), &text, &config).unwrap();
    let middle = text.len() / 2;
    format_text_range(Path::new("file.ini"), &text, middle..middle, &config).unwrap();
    assert!(start.elapsed().as_secs() < 5, "took {:?}", start.elapsed());
  }
}

#[test]
fn should_use_global_config() {
  let global_config = GlobalConfiguration {
    use_tabs: Some(true),
    new_line_kind: Some(NewLineKind::CarriageReturnLineFeed),
    ..Default::default()
  };
  let config = resolve_config(ConfigKeyMap::new(), &global_config).config;
  let result = format_text(Path::new("file.ini"), "[a]\n  x=1\n", &config).unwrap();
  assert_eq!(result.as_deref(), Some("[a]\r\n\tx = 1\r\n"));
}

#[test]
fn should_indent_files_written_by_git_with_tabs_unless_plugin_configured() {
  let text = "[a]\n  x = 1\n";
  // the global `useTabs` only applies to files that git doesn't write
  let global_config = GlobalConfiguration {
    use_tabs: Some(false),
    ..Default::default()
  };
  let config = resolve_config(ConfigKeyMap::new(), &global_config).config;
  let result = format_text(Path::new(".gitconfig"), text, &config).unwrap();
  assert_eq!(result.as_deref(), Some("[a]\n\tx = 1\n"));
  assert_eq!(format_text(Path::new("file.ini"), text, &config).unwrap(), None);

  let config = ConfigurationBuilder::new().use_tabs(false).build();
  assert_eq!(format_text(Path::new(".gitconfig"), text, &config).unwrap(), None);

  // a global `useTabs` of `true` still applies to other files
  let global_config = GlobalConfiguration {
    use_tabs: Some(true),
    ..Default::default()
  };
  let config = resolve_config(ConfigKeyMap::new(), &global_config).config;
  let result = format_text(Path::new("file.ini"), text, &config).unwrap();
  assert_eq!(result.as_deref(), Some("[a]\n\tx = 1\n"));
}

#[test]
fn should_report_unclosed_section_header() {
  let config = ConfigurationBuilder::new().build();
  let err = format_text(Path::new("file.ini"), "[a]\nx = 1\n[b\ny = 2\n", &config).unwrap_err();
  assert_eq!(
    err.to_string(),
    "Expected a `]` to close the section header. (line 3, column 3)\n\n  [b\n    ^"
  );
  let err = format_text_range(Path::new("file.ini"), "x   =   1\n[b\n", 0..1, &config).unwrap_err();
  assert!(err.to_string().contains("line 2, column 3"));
}

#[test]
fn should_not_read_unclosed_bracket_in_value_as_section_header() {
  let config = ConfigurationBuilder::new().build();
  let result = format_text(Path::new("file.ini"), "x=a\n    [b\n", &config).unwrap();
  assert_eq!(result.as_deref(), Some("x = a\n  [b\n"));
}

#[test]
fn should_leave_file_with_ignore_file_comment_when_formatting_range() {
  let config = ConfigurationBuilder::new().build();
  let text = "# dprint-ignore-file\nx   =   1\ny   =   2\n";
  assert_eq!(
    format_text_range(Path::new("file.ini"), text, 25..26, &config).unwrap(),
    None
  );
}

/// Formatting must never change what an INI reader reads from the file, so the formatted output of
/// each spec is read back with a reader like Python's `configparser` and compared.
#[test]
fn should_keep_values_of_spec_inputs() {
  for indent_entries in ["maintain", "always", "never"] {
    for use_tabs in [false, true] {
      let config = {
        let mut builder = ConfigurationBuilder::new();
        builder
          .insert("indentEntries", indent_entries.to_string().into())
          .use_tabs(use_tabs)
          .align_entries(true);
        builder.build()
      };
      for input in spec_inputs(Path::new("tests/specs")) {
        let Ok(Some(formatted)) = format_text(Path::new("file.ini"), &input, &config) else {
          continue;
        };
        assert_eq!(
          read_values(&formatted, false),
          read_values(&input, false),
          "{indent_entries} {use_tabs}:\n{input}\n---\n{formatted}"
        );
      }
    }
  }
}

/// Readers like inih (for a `;`) or `configparser` with `inline_comment_prefixes` (as Pylint uses
/// it) also read a `;` or `#` after whitespace as starting an inline comment, so the spacing around
/// the `=` of an entry can't change where one starts.
#[test]
fn should_keep_values_of_spec_inputs_with_inline_comments() {
  for space_surrounding_equals in [true, false] {
    let config = ConfigurationBuilder::new()
      .space_surrounding_equals(space_surrounding_equals)
      .align_entries(true)
      .build();
    for input in spec_inputs(Path::new("tests/specs")) {
      let Ok(Some(formatted)) = format_text(Path::new("file.ini"), &input, &config) else {
        continue;
      };
      assert_eq!(
        read_values(&formatted, true),
        read_values(&input, true),
        "{space_surrounding_equals}:\n{input}\n---\n{formatted}"
      );
    }
  }
}

/// The schema's defaults must be what the plugin resolves without any configuration, and every
/// property must be in exactly one of its sections.
#[test]
fn should_have_schema_matching_config() {
  let schema: Value = serde_json::from_str(include_str!("../deployment/schema.json")).unwrap();
  let properties = schema["properties"].as_object().unwrap();

  let resolved =
    serde_json::to_value(resolve_config(ConfigKeyMap::new(), &GlobalConfiguration::default()).config).unwrap();
  let resolved = resolved.as_object().unwrap();
  assert_eq!(
    properties.keys().collect::<BTreeSet<_>>(),
    resolved.keys().collect::<BTreeSet<_>>()
  );
  for (name, property) in properties {
    assert_eq!(property["default"], resolved[name], "default of {name}");
  }

  let mut section_names = Vec::new();
  for section in schema["x-sections"].as_array().unwrap() {
    for name in section["properties"].as_array().unwrap() {
      section_names.push(name.as_str().unwrap());
    }
  }
  assert_eq!(section_names.len(), properties.len());
  assert_eq!(
    section_names.into_iter().collect::<BTreeSet<_>>(),
    properties.keys().map(|name| name.as_str()).collect::<BTreeSet<_>>()
  );
}

/// Reads the sections, keys and values of a file the way Python's `configparser` does with its
/// default options, except that keys keep their case and a section may repeat. Each value is
/// the stripped lines of its entry, including the ones indented further than it. With
/// `inline_comments`, a `;` or `#` after whitespace starts a comment too, as it does with
/// `inline_comment_prefixes=(";", "#")`.
fn read_values(text: &str, inline_comments: bool) -> Vec<(String, String, Vec<String>)> {
  let mut values: Vec<(String, String, Vec<String>)> = Vec::new();
  let mut section = String::new();
  let mut entry_indent = None;
  for line in text.lines() {
    if line.trim().starts_with([';', '#']) {
      continue;
    }
    let line = if inline_comments {
      without_inline_comment(line)
    } else {
      line
    };
    let trimmed = line.trim();
    let indent = line.len() - line.trim_start().len();
    if trimmed.is_empty() {
      if entry_indent.is_some() {
        values.last_mut().unwrap().2.push(String::new());
      }
      continue;
    }
    if let Some(entry_indent) = entry_indent
      && indent > entry_indent
    {
      values.last_mut().unwrap().2.push(trimmed.to_string());
      continue;
    }
    if trimmed.starts_with('[') {
      section = trimmed.to_string();
      entry_indent = None;
      continue;
    }
    let (key, value) = match trimmed.split_once('=') {
      Some((key, value)) => (key.trim(), value.trim()),
      None => (trimmed, ""),
    };
    values.push((section.clone(), key.to_string(), vec![value.to_string()]));
    entry_indent = Some(indent);
  }
  for (_, _, lines) in &mut values {
    while lines.last().is_some_and(|line| line.is_empty()) {
      lines.pop();
    }
  }
  values
}

/// The line up to a `;` or `#` that follows whitespace.
fn without_inline_comment(line: &str) -> &str {
  let end = line
    .char_indices()
    .find(|(index, c)| matches!(c, ';' | '#') && line[..*index].ends_with(char::is_whitespace))
    .map(|(index, _)| index)
    .unwrap_or(line.len());
  &line[..end]
}

/// The input text of each spec in the spec files beneath `dir`.
fn spec_inputs(dir: &Path) -> Vec<String> {
  let mut inputs = Vec::new();
  for entry in std::fs::read_dir(dir).unwrap() {
    let path = entry.unwrap().path();
    if path.is_dir() {
      inputs.extend(spec_inputs(&path));
      continue;
    }
    let text = std::fs::read_to_string(&path)
      .unwrap()
      .replace("\r\n", "\n")
      .replace("[|", "")
      .replace("|]", "");
    let mut current: Option<Vec<&str>> = None;
    for line in text.lines() {
      if line.starts_with("== ") && line.ends_with(" ==") {
        current = Some(Vec::new());
      } else if line == "[expect]" {
        if let Some(lines) = current.take() {
          inputs.push(lines.join("\n").trim_end().to_string() + "\n");
        }
      } else if let Some(lines) = current.as_mut() {
        lines.push(line);
      }
    }
  }
  inputs
}
