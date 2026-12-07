use std::path::Path;

use dprint_core::configuration::resolve_new_line_kind;
use dprint_core::plugins::is_same_text;

use crate::ast::Document;
use crate::ast::ItemKind;
use crate::configuration::Configuration;
use crate::error::FormatError;
use crate::error::ParseError;
use crate::generation::generate_items;
use crate::parser;

/// Formats the text of an INI file, returning `None` when it's already formatted.
pub fn format_text(file_path: &Path, text: &str, config: &Configuration) -> Result<Option<String>, FormatError> {
  let body = strip_bom(text);
  let document = parse(body)?;
  if is_ignored_file(&document) {
    return Ok(None);
  }

  let new_line = resolve_new_line_kind(body, config.new_line_kind);
  let mut result = String::with_capacity(body.len());
  let item_texts = generate_items(&document, body, config, config.use_tabs_for(file_path));
  for (index, (item, item_text)) in document.items.iter().zip(item_texts.iter()).enumerate() {
    if index > 0 && item_texts.is_ignored(index - 1) && item_texts.is_ignored(index) {
      // the blank lines within an ignored section are kept as they were too
      push_blank_lines_between(
        &mut result,
        &body[document.items[index - 1].range.end..item.range.start],
        new_line,
      );
    } else if index > 0 && item.blank_line_before {
      result.push_str(new_line);
    }
    push_lines(&mut result, item_text, new_line);
    result.push_str(new_line);
  }
  Ok(if is_same_text(&result, text) {
    None
  } else {
    Some(result)
  })
}

/// Parses the text, rendering a syntax error with the line it's on.
pub(crate) fn parse(text: &str) -> Result<Document<'_>, ParseError> {
  parser::parse(text).map_err(|err| {
    let line_start = text[..err.position].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let line_end = text[line_start..]
      .find('\n')
      .map(|index| line_start + index)
      .unwrap_or(text.len());
    let line_text = text[line_start..line_end].trim_end_matches('\r');
    let line_number = text[..line_start].matches('\n').count() + 1;
    let column = text[line_start..err.position].chars().count() + 1;
    ParseError::new(format!(
      "{} (line {line_number}, column {column})\n\n  {line_text}\n  {}^",
      err.message,
      " ".repeat(column - 1)
    ))
  })
}

/// Whether the file starts with a `dprint-ignore-file` comment, among the comments at its top.
pub(crate) fn is_ignored_file(document: &Document) -> bool {
  document
    .items
    .iter()
    .map_while(|item| match &item.kind {
      ItemKind::Comment(comment) => Some(comment),
      _ => None,
    })
    .any(|comment| comment.is_ignore_file())
}

pub(crate) fn strip_bom(text: &str) -> &str {
  text.strip_prefix('\u{FEFF}').unwrap_or(text)
}

/// Pushes text whose lines are separated by `\n`, separating them by `new_line` instead.
pub(crate) fn push_lines(result: &mut String, text: &str, new_line: &str) {
  if new_line == "\n" {
    result.push_str(text);
    return;
  }
  for (index, line) in text.split('\n').enumerate() {
    if index > 0 {
      result.push_str(new_line);
    }
    result.push_str(line);
  }
}

/// Pushes the blank lines in the text between two items, which starts with the line break of the
/// first item's last line, each followed by `new_line`.
fn push_blank_lines_between(result: &mut String, between: &str, new_line: &str) {
  // each line break after the first ends a blank line
  let mut line_breaks = memchr::memchr_iter(b'\n', between.as_bytes());
  let Some(mut start) = line_breaks.next().map(|index| index + 1) else {
    return;
  };
  for end in line_breaks {
    let line = &between[start..end];
    result.push_str(line.strip_suffix('\r').unwrap_or(line));
    result.push_str(new_line);
    start = end + 1;
  }
}

#[cfg(test)]
mod test {
  use super::*;
  use crate::configuration::ConfigurationBuilder;
  use dprint_core::configuration::NewLineKind;

  #[test]
  fn strips_bom() {
    let config = ConfigurationBuilder::new().build();
    let result = format_text(Path::new("file.ini"), "\u{FEFF}[a]\nb = 1\n", &config).unwrap();
    assert_eq!(result.unwrap(), "[a]\nb = 1\n");
  }

  #[test]
  fn writes_ignored_lines_with_configured_line_endings() {
    let text = "; dprint-ignore\r\n[a]\r\nx   =   1\r\n  more  \r\n\r\n  \r\ny   =   2\r\n";
    let config = ConfigurationBuilder::new().new_line_kind(NewLineKind::LineFeed).build();
    let result = format_text(Path::new("file.ini"), text, &config).unwrap();
    assert_eq!(
      result.unwrap(),
      "; dprint-ignore\n[a]\nx   =   1\n  more  \n\n  \ny   =   2\n"
    );

    let config = ConfigurationBuilder::new()
      .new_line_kind(NewLineKind::CarriageReturnLineFeed)
      .build();
    let lf_text = text.replace("\r\n", "\n");
    let result = format_text(Path::new("file.ini"), &lf_text, &config).unwrap();
    assert_eq!(result.unwrap(), text);
  }
}
