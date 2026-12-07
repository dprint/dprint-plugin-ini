use std::ops::Range;
use std::path::Path;

use dprint_core::configuration::NewLineKind;
use dprint_core::configuration::resolve_new_line_kind;

use crate::ast::ContinuationLine;
use crate::ast::Document;
use crate::ast::Item;
use crate::ast::ItemKind;
use crate::configuration::Configuration;
use crate::error::FormatError;
use crate::format_text::format_text;
use crate::format_text::is_ignored_file;
use crate::format_text::parse;
use crate::format_text::push_lines;
use crate::format_text::strip_bom;
use crate::generation::generate_items;
use dprint_core::plugins::is_same_text;

/// Formats only the comments, section headers and entries that the provided byte range touches.
///
/// The text outside of those is left as it was, including the blank lines above and below them,
/// the line endings and any byte order mark. An empty range is a cursor, which touches whatever is
/// on its line. A range that touches both the first and last item of the file formats all of it,
/// and one that only touches blank lines formats nothing.
///
/// When formatting only those would change what the rest of the file means or how it formats
/// later (ex. indenting one entry of a section but not the one above it, which makes it read as
/// part of that entry's value), the sections they are in are formatted instead, and failing that
/// the whole file.
pub fn format_text_range(
  file_path: &Path,
  text: &str,
  range: Range<usize>,
  config: &Configuration,
) -> Result<Option<String>, FormatError> {
  let body = strip_bom(text);
  let bom_len = text.len() - body.len();
  let end = range.end.saturating_sub(bom_len).min(body.len());
  let range = range.start.saturating_sub(bom_len).min(end)..end;
  // also what formats a file that only has blank lines, which has nothing to touch
  if range.start == 0 && range.end == body.len() {
    return format_text(file_path, text, config);
  }

  let document = parse(body)?;
  if is_ignored_file(&document) {
    return Ok(None);
  }
  let Some(touched) = find_touched(body, &document.items, &range) else {
    return Ok(None);
  };
  // the blank lines at the start of the file and the newline at its end belong to no item, so
  // they are only formatted along with all of it
  if touched == (0..document.items.len()) {
    return format_text(file_path, text, config);
  }

  // the formatted lines keep the line endings of the rest of the file, since changing those is up
  // to formatting all of it
  let new_line = resolve_new_line_kind(body, NewLineKind::Auto);
  let item_texts = generate_items(&document, body, config, config.use_tabs_for(file_path));
  let formatted = format_text(file_path, text, config)?.unwrap_or_else(|| text.to_string());
  let structure = structure(&document);
  let sections = widen_to_sections(&document.items, touched.clone());
  for items in [touched, sections] {
    if items == (0..document.items.len()) {
      break;
    }
    let mut result = String::with_capacity(text.len());
    result.push_str(&text[..bom_len]);
    let mut last_end = 0;
    for index in items {
      let item_range = &document.items[index].range;
      result.push_str(&body[last_end..item_range.start]);
      push_lines(&mut result, &item_texts[index], new_line);
      last_end = item_range.end;
    }
    result.push_str(&body[last_end..]);
    // changing the indentation of some lines but not the ones around them can change which lines
    // continue the value above them, so the result must hold the same items and lines as before
    let is_same = parse(strip_bom(&result)).is_ok_and(|document| self::structure(&document) == structure)
      && format_text(file_path, &result, config)?.as_ref().unwrap_or(&result) == &formatted;
    if is_same {
      return Ok(if is_same_text(&result, text) {
        None
      } else {
        Some(result)
      });
    }
  }
  Ok(if is_same_text(&formatted, text) {
    None
  } else {
    Some(formatted)
  })
}

/// The kind of each item along with the kinds of the lines that continue it.
fn structure(document: &Document) -> Vec<(u8, Vec<u8>)> {
  document
    .items
    .iter()
    .map(|item| match &item.kind {
      ItemKind::Comment(_) => (0, Vec::new()),
      ItemKind::SectionHeader(_) => (1, Vec::new()),
      ItemKind::Entry(entry) => (
        2,
        entry
          .continuation
          .iter()
          .map(|line| match line {
            ContinuationLine::Blank => 0,
            ContinuationLine::Indented { .. } => 1,
            ContinuationLine::Comment(_) => 2,
            ContinuationLine::Escaped(_) => 3,
          })
          .collect(),
      ),
    })
    .collect()
}

/// Widens the items to all of the sections they are in, from the header of the first to the last
/// item of the last.
fn widen_to_sections(items: &[Item], touched: Range<usize>) -> Range<usize> {
  let is_header = |item: &Item| matches!(item.kind, ItemKind::SectionHeader(_));
  let start = items[..touched.start + 1].iter().rposition(is_header).unwrap_or(0);
  let end = items[touched.end..]
    .iter()
    .position(is_header)
    .map(|position| touched.end + position)
    .unwrap_or(items.len());
  start..end
}

/// The indexes of the items the range touches, if any.
///
/// A cursor touches an item from anywhere on its lines, but a selection needs to hold some of the
/// item itself, so that one ending in the indentation of the next line doesn't format that line.
fn find_touched(text: &str, items: &[Item], range: &Range<usize>) -> Option<Range<usize>> {
  let mut touched = (0..items.len()).filter(|index| {
    let item_range = &items[*index].range;
    if range.is_empty() {
      // to the end of the last line, including any trailing whitespace a cursor could be in
      let line_end = text[item_range.end..]
        .find('\n')
        .map(|index| item_range.end + index)
        .unwrap_or(text.len());
      item_range.start <= range.start && range.start <= line_end
    } else {
      let indent_len = text[item_range.clone()].len() - text[item_range.clone()].trim_start_matches([' ', '\t']).len();
      range.start < item_range.end && range.end > item_range.start + indent_len
    }
  });
  let first = touched.next()?;
  let last = touched.next_back().unwrap_or(first);
  Some(first..last + 1)
}

#[cfg(test)]
mod test {
  use super::*;
  use crate::configuration::ConfigurationBuilder;
  use crate::configuration::IndentKind;

  #[test]
  fn formats_only_touched_items() {
    let config = ConfigurationBuilder::new().build();
    assert_eq!(
      format_b(&config, "a   =   1\nb   =   2\nc   =   3\n"),
      "a   =   1\nb = 2\nc   =   3\n"
    );
  }

  #[test]
  fn keeps_bom_outside_range() {
    let config = ConfigurationBuilder::new().build();
    let output = format_b(&config, "\u{FEFF}a   =   1\nb   =   2\nc   =   3\n");
    assert_eq!(output, "\u{FEFF}a   =   1\nb = 2\nc   =   3\n");
  }

  #[test]
  fn keeps_file_line_endings() {
    let config = ConfigurationBuilder::new().new_line_kind(NewLineKind::LineFeed).build();
    let output = format_b(&config, "a   =   1\r\nb   =   2\r\n   more  \r\nc   =   3\r\n");
    assert_eq!(output, "a   =   1\r\nb = 2\r\n  more\r\nc   =   3\r\n");
  }

  #[test]
  fn keeps_blank_lines_around_range() {
    let config = ConfigurationBuilder::new().build();
    let output = format_b(&config, "a   =   1\n\n\n\nb   =   2\n\n\n\nc   =   3\n");
    assert_eq!(output, "a   =   1\n\n\n\nb = 2\n\n\n\nc   =   3\n");
  }

  #[test]
  fn formats_item_cursor_is_in_trailing_whitespace_of() {
    let config = ConfigurationBuilder::new().build();
    let text = "a   =   1\nb   =   2   \nc   =   3\n";
    let cursor = text.find("   \n").unwrap() + 3;
    let output = format_text_range(Path::new("file.ini"), text, cursor..cursor, &config).unwrap();
    assert_eq!(output.as_deref(), Some("a   =   1\nb = 2\nc   =   3\n"));
  }

  #[test]
  fn does_not_format_line_selection_ends_in_indentation_of() {
    let config = ConfigurationBuilder::new().build();
    let text = "[s]\n  a   =   1\n  b   =   2\n";
    let start = text.find('a').unwrap();
    let end = text.find("  b").unwrap() + 1;
    let output = format_text_range(Path::new("file.ini"), text, start..end, &config).unwrap();
    assert_eq!(output.as_deref(), Some("[s]\n  a = 1\n  b   =   2\n"));
  }

  #[test]
  fn formats_whole_file_when_touching_first_and_last_items() {
    let config = ConfigurationBuilder::new().build();
    let output = format_text_range(Path::new("file.ini"), "\n\na   =   1\nb   =   2", 3..14, &config).unwrap();
    assert_eq!(output.as_deref(), Some("a = 1\nb = 2\n"));
  }

  #[test]
  fn does_not_format_blank_lines_or_already_formatted_items() {
    let config = ConfigurationBuilder::new().build();
    let text = "a   =   1\n\n\nb = 2\nc   =   3\n";
    let output = format_text_range(Path::new("file.ini"), text, 11..11, &config).unwrap();
    assert_eq!(output, None);
    let start = text.find('b').unwrap();
    let output = format_text_range(Path::new("file.ini"), text, start..start + 1, &config).unwrap();
    assert_eq!(output, None);
  }

  #[test]
  fn clamps_range_past_end_of_file() {
    let config = ConfigurationBuilder::new().build();
    let text = "a   =   1\nb   =   2\n\n";
    let output = format_text_range(Path::new("file.ini"), text, 12..500, &config).unwrap();
    assert_eq!(output.as_deref(), Some("a   =   1\nb = 2\n\n"));
    let output = format_text_range(Path::new("file.ini"), text, 400..500, &config).unwrap();
    assert_eq!(output, None);
  }

  #[test]
  fn uses_whole_file_to_decide_indentation_and_alignment() {
    let config = ConfigurationBuilder::new().align_entries(true).build();
    let output = format_b(&config, "[s]\n  a=1\nb=2\nlong=3\n");
    assert_eq!(output, "[s]\n  a=1\n  b    = 2\nlong=3\n");
  }

  #[test]
  fn formats_section_when_indenting_one_entry_would_continue_another() {
    let config = ConfigurationBuilder::new().build();
    let output = format_b(
      &config,
      "[core]
	a = 1
	b   =   2
[x]
	c = 3
",
    );
    assert_eq!(
      output,
      "[core]
  a = 1
  b = 2
[x]
	c = 3
"
    );

    let config = ConfigurationBuilder::new().indent_entries(IndentKind::Always).build();
    let output = format_b(
      &config,
      "a = 1
[s]
x = 1
b   =   2
",
    );
    assert_eq!(
      output,
      "a = 1
[s]
  x = 1
  b = 2
"
    );
  }

  #[test]
  fn formats_whole_file_when_formatting_sections_would_change_its_meaning() {
    // de-indenting the entries of `[s]` makes the indented header below read as part of a value
    let config = ConfigurationBuilder::new().indent_entries(IndentKind::Never).build();
    let output = format_b(
      &config,
      "[s]
    a = 1
    b   =   2
  [t]
  c = 3
",
    );
    assert_eq!(
      output,
      "[s]
a = 1
b = 2
[t]
c = 3
"
    );
  }

  #[test]
  fn leaves_ignored_items_in_range() {
    let config = ConfigurationBuilder::new().build();
    let text = "a   =   1\n; dprint-ignore\nb   =   2\nc   =   3\n";
    let start = text.find('b').unwrap();
    let output = format_text_range(Path::new("file.ini"), text, start..start, &config).unwrap();
    assert_eq!(output, None);
    let end = text.find('c').unwrap() + 1;
    let output = format_text_range(Path::new("file.ini"), text, start..end, &config).unwrap();
    assert_eq!(
      output.as_deref(),
      Some("a   =   1\n; dprint-ignore\nb   =   2\nc = 3\n")
    );
  }

  fn format_b(config: &Configuration, text: &str) -> String {
    let start = text.find('b').unwrap();
    format_text_range(Path::new("file.ini"), text, start..start + 1, config)
      .unwrap()
      .unwrap()
  }
}
