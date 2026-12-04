use std::path::Path;

use dprint_core::configuration::resolve_new_line_kind;

use crate::ast::Document;
use crate::ast::ItemKind;
use crate::configuration::Configuration;
use crate::error::FormatError;
use crate::error::ParseError;
use crate::generation::generate_items;
use crate::parser;

/// Formats the text of an INI file, returning `None` when it's already formatted.
pub fn format_text(_file_path: &Path, text: &str, config: &Configuration) -> Result<Option<String>, FormatError> {
  let body = strip_bom(text);
  let document = parse(body)?;
  if is_ignored_file(&document) {
    return Ok(None);
  }

  let new_line = resolve_new_line_kind(body, config.new_line_kind);
  let mut result = String::with_capacity(body.len());
  let item_texts = generate_items(&document, body, config);
  for (index, (item, item_text)) in document.items.iter().zip(item_texts.iter()).enumerate() {
    if index > 0 && item.blank_line_before {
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

/// Whether the formatted text is the same as the text, which it usually is since most files are
/// already formatted (and dprint formats its output again to check it's stable).
pub(crate) fn is_same_text(formatted: &str, text: &str) -> bool {
  if cfg!(target_arch = "wasm32") {
    // comparing slices calls `memcmp`, which compares a byte at a time in wasm
    is_same_by_chunks(formatted.as_bytes(), text.as_bytes())
  } else {
    formatted == text
  }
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

/// Whether the bytes are the same, comparing them 16 at a time, since arrays of a known size are
/// compared many bytes at a time.
fn is_same_by_chunks(a: &[u8], b: &[u8]) -> bool {
  if a.len() != b.len() {
    return false;
  }
  let (a_chunks, a_rest) = a.as_chunks::<16>();
  let (b_chunks, b_rest) = b.as_chunks::<16>();
  a_chunks
    .iter()
    .zip(b_chunks)
    .all(|(a_chunk, b_chunk)| a_chunk == b_chunk)
    && a_rest == b_rest
}

#[cfg(test)]
mod test {
  use super::*;
  use crate::configuration::ConfigurationBuilder;

  #[test]
  fn compares_by_chunks_like_comparing_slices() {
    let text = (0..100u8).collect::<Vec<_>>();
    for len in 0..text.len() {
      let a = &text[..len];
      assert!(is_same_by_chunks(a, a));
      assert!(!is_same_by_chunks(a, &text[..len + 1]));
      // a difference at every position, so it's in a chunk and in the remainder
      for at in 0..len {
        let mut b = a.to_vec();
        b[at] ^= 1;
        assert!(!is_same_by_chunks(a, &b), "{len} {at}");
      }
    }
  }

  #[test]
  fn strips_bom() {
    let config = ConfigurationBuilder::new().build();
    let result = format_text(Path::new("file.ini"), "\u{FEFF}[a]\nb = 1\n", &config).unwrap();
    assert_eq!(result.unwrap(), "[a]\nb = 1\n");
  }
}
