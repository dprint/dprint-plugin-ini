use crate::ast::*;

/// Why a file couldn't be parsed, and the byte position in it where that was found.
pub struct SyntaxError {
  pub message: &'static str,
  pub position: usize,
}

/// Parses the text of an INI file.
///
/// The parser is lenient, since INI has no specification to hold a file to. A line is a comment
/// when it starts with `;` or `#`, a section header when it starts with `[`, and an entry
/// otherwise. The only error is a section header without a `]`.
pub fn parse(text: &str) -> Result<Document<'_>, SyntaxError> {
  let mut parser = Parser {
    lines: split_lines(text),
    index: 0,
    after_ignore_comment: false,
    in_ignored_section: false,
  };
  let mut items = Vec::new();
  while let Some(item) = parser.parse_item()? {
    items.push(item);
  }
  Ok(Document { items })
}

struct Line<'a> {
  start: usize,
  /// The text of the line without its line break.
  text: &'a str,
}

impl Line<'_> {
  fn end(&self) -> usize {
    self.start + self.text.len()
  }

  fn is_blank(&self) -> bool {
    self.text.trim_start_matches([' ', '\t']).is_empty()
  }
}

struct Parser<'a> {
  lines: Vec<Line<'a>>,
  index: usize,
  /// Whether the last item was a `dprint-ignore` comment, which leaves the next one as it is.
  after_ignore_comment: bool,
  /// Whether the items are in a section whose header is below a `dprint-ignore` comment, which
  /// leaves the whole section as it is.
  in_ignored_section: bool,
}

impl<'a> Parser<'a> {
  fn parse_item(&mut self) -> Result<Option<Item<'a>>, SyntaxError> {
    let mut blank_line_before = false;
    while self.index < self.lines.len() && self.lines[self.index].is_blank() {
      blank_line_before = true;
      self.index += 1;
    }
    let Some(line) = self.lines.get(self.index) else {
      return Ok(None);
    };
    self.index += 1;
    let start = line.start;
    let (indent, rest) = split_indent(line.text);
    let rest = trim_line_end(rest);
    let kind = if is_comment(rest) {
      ItemKind::Comment(Comment { indent, text: rest })
    } else if rest.starts_with('[') {
      if !rest.contains(']') {
        return Err(SyntaxError {
          message: "Expected a `]` to close the section header.",
          position: line.start + indent.len() + rest.len(),
        });
      }
      ItemKind::SectionHeader(SectionHeader { indent, text: rest })
    } else {
      let kind = parse_entry_kind(rest);
      let continuation = self.parse_continuation(indent.len(), ends_with_escape(rest));
      ItemKind::Entry(Entry {
        indent,
        kind,
        continuation,
      })
    };
    let ignored = if matches!(kind, ItemKind::SectionHeader(_)) {
      // a section header starts a new section, ignored only when the header is
      self.in_ignored_section = self.after_ignore_comment;
      self.after_ignore_comment
    } else {
      self.after_ignore_comment || self.in_ignored_section
    };
    // a `dprint-ignore` comment still applies when it's ignored itself (ex. in an ignored section)
    self.after_ignore_comment = matches!(&kind, ItemKind::Comment(comment) if comment.is_ignore());
    Ok(Some(Item {
      range: start..self.lines[self.index - 1].end(),
      blank_line_before,
      ignored,
      kind,
    }))
  }

  /// Takes the lines after an entry that continue its value.
  ///
  /// Readers like Python's `configparser` read a line indented further than an entry as more of
  /// its value, even across blank lines and comments, so those are only part of the value when
  /// such a line comes after them. Readers like Git and systemd instead join a line ending in a
  /// backslash to the one after it.
  fn parse_continuation(&mut self, entry_indent_len: usize, mut escaped: bool) -> Vec<ContinuationLine<'a>> {
    let mut lines = Vec::new();
    // the blank lines and comments since the last line of the value
    let mut pending = Vec::new();
    let mut index = self.index;
    while let Some(line) = self.lines.get(index) {
      if escaped {
        let text = trim_line_end(line.text);
        escaped = ends_with_escape(text);
        lines.push(ContinuationLine::Escaped(text));
      } else if line.is_blank() {
        pending.push(ContinuationLine::Blank);
      } else {
        let (indent, rest) = split_indent(line.text);
        let rest = trim_line_end(rest);
        if is_comment(rest) {
          // a comment indented with the lines of the value keeps its place among them
          pending.push(if indent.len() > entry_indent_len {
            ContinuationLine::Indented { indent, text: rest }
          } else {
            ContinuationLine::Comment(Comment { indent, text: rest })
          });
        } else if indent.len() > entry_indent_len {
          escaped = ends_with_escape(rest);
          lines.append(&mut pending);
          lines.push(ContinuationLine::Indented { indent, text: rest });
        } else {
          break;
        }
      }
      index += 1;
      if pending.is_empty() {
        self.index = index;
      }
    }
    lines
  }
}

/// The characters that make an operator along with the `=` after them (ex. `+=`).
const OPERATOR_CHARS: [char; 14] = ['+', '-', '*', '/', '&', '|', '^', '!', '?', ':', '~', '.', '<', '>'];

/// Splits a key/value line at its first `=`.
fn parse_entry_kind(text: &str) -> EntryKind<'_> {
  let Some(equals_index) = text.find('=') else {
    return EntryKind::Text(text);
  };
  let raw_key = &text[..equals_index];
  let raw_value = &text[equals_index + 1..];
  let key = raw_key.trim_end_matches([' ', '\t']);
  let value = raw_value.trim_start_matches([' ', '\t']);
  // in `web1 ansible_host=10.0.0.1`, the `=` binds more tightly than the space, so it's left alone
  let spaced = key.len() != raw_key.len() || value.len() != raw_value.len();
  let is_pairs = !spaced && key.contains([' ', '\t']) && !is_quoted(key);
  // `+=`, `:=` and `==` are operators in some dialects, which a space within would break
  let is_operator = key.ends_with(OPERATOR_CHARS) || value.starts_with('=');
  // readers like `configparser` split at a `:` as well, so spaces added after it would be part of
  // the value for them
  let has_colon = key.contains(':');
  // readers like inih (for a `;`) or `configparser` with inline comments read a `;` or `#` as
  // starting an inline comment only after whitespace, so a space added before one (ex. in
  // `color=#ff0000`) would empty the value for them
  let is_unspaced_comment_char = value.len() == raw_value.len() && is_comment(value);
  if is_pairs || is_operator || has_colon || is_unspaced_comment_char {
    EntryKind::Text(text)
  } else {
    EntryKind::KeyValue { key, value }
  }
}

/// Whether the text is a single quoted string, like the keys of a Windows registry file.
fn is_quoted(text: &str) -> bool {
  text.len() >= 2
    && ((text.starts_with('"') && text.ends_with('"')) || (text.starts_with('\'') && text.ends_with('\'')))
}

fn split_lines(text: &str) -> Vec<Line<'_>> {
  // the newline at the end of the file ends its last line rather than starting another
  let text = text.strip_suffix('\n').unwrap_or(text);
  let mut lines = Vec::new();
  let mut start = 0;
  // `memchr_iter` finds the newlines many bytes at a time, which `split` doesn't for short lines
  for end in memchr::memchr_iter(b'\n', text.as_bytes()).chain([text.len()]) {
    let line = &text[start..end];
    lines.push(Line {
      start,
      text: line.strip_suffix('\r').unwrap_or(line),
    });
    start = end + 1;
  }
  lines
}

fn split_indent(text: &str) -> (&str, &str) {
  let rest = text.trim_start_matches([' ', '\t']);
  (&text[..text.len() - rest.len()], rest)
}

fn is_comment(text: &str) -> bool {
  text.starts_with([';', '#'])
}

/// Removes the spaces and tabs at the end of a line, unless they come after a backslash, since
/// removing them would join the next line to this one for readers that read a backslash at the end
/// of a line that way.
pub fn trim_line_end(text: &str) -> &str {
  let trimmed = text.trim_end_matches([' ', '\t']);
  if trimmed.len() != text.len() && trimmed.ends_with('\\') {
    text
  } else {
    trimmed
  }
}

/// Whether the line ends in a backslash that isn't itself escaped.
fn ends_with_escape(text: &str) -> bool {
  let backslashes = text.len() - text.trim_end_matches('\\').len();
  backslashes % 2 == 1
}

#[cfg(test)]
mod test {
  use super::*;

  #[test]
  fn parses_items() {
    let text = "; top\n[a]\nk = v\n  more\n\n# c\nflag\n";
    let document = parse(text).ok().unwrap();
    let kinds = document
      .items
      .iter()
      .map(|item| match &item.kind {
        ItemKind::Comment(c) => format!("comment {}", c.text),
        ItemKind::SectionHeader(h) => format!("header {}", h.text),
        ItemKind::Entry(e) => match &e.kind {
          EntryKind::KeyValue { key, value } => format!("entry {key}={value} +{}", e.continuation.len()),
          EntryKind::Text(text) => format!("text {text} +{}", e.continuation.len()),
        },
      })
      .collect::<Vec<_>>();
    assert_eq!(
      kinds,
      [
        "comment ; top",
        "header [a]",
        "entry k=v +1",
        "comment # c",
        "text flag +0"
      ]
    );
    assert!(document.items[3].blank_line_before);
    assert_eq!(&text[document.items[2].range.clone()], "k = v\n  more");
  }

  #[test]
  fn takes_blank_lines_and_comments_into_value_only_when_value_continues() {
    let document = parse("k = v\n\n; c\n  more\n\n; after\nnext = 1\n").ok().unwrap();
    assert_eq!(document.items.len(), 3);
    let ItemKind::Entry(entry) = &document.items[0].kind else {
      panic!();
    };
    assert_eq!(entry.continuation.len(), 3);
    assert!(document.items[1].blank_line_before);
  }

  #[test]
  fn continues_after_backslash() {
    let document = parse("k = a \\\nb=c\\\\\nd=e\n").ok().unwrap();
    assert_eq!(document.items.len(), 2);
  }

  #[test]
  fn marks_items_left_by_ignore_comments() {
    let text = "a = 1
; dprint-ignore
b = 2
c = 3
; dprint-ignore
[s]
d = 4
; dprint-ignore
[t]
e = 5
[u]
f = 6
; dprint-ignore
";
    let document = parse(text).ok().unwrap();
    let ignored = document
      .items
      .iter()
      .filter(|item| item.ignored)
      .map(|item| &text[item.range.clone()])
      .collect::<Vec<_>>();
    // the ignore comment above `[t]` is in the ignored section `[s]`, and still applies
    assert_eq!(ignored, ["b = 2", "[s]", "d = 4", "; dprint-ignore", "[t]", "e = 5"]);
  }

  #[test]
  fn errors_for_unclosed_section_header() {
    let Err(err) = parse("a = 1\n[section\n") else {
      panic!();
    };
    assert_eq!(err.position, 14);
  }

  #[test]
  fn reads_unspaced_key_with_space_as_text() {
    assert!(matches!(parse_entry_kind("a b=c"), EntryKind::Text(_)));
    assert!(matches!(parse_entry_kind("a b = c"), EntryKind::KeyValue { .. }));
    assert!(matches!(parse_entry_kind("a=b c"), EntryKind::KeyValue { .. }));
  }
}
