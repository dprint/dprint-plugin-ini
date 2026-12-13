//! The syntax tree of an INI file.
//!
//! INI has no specification, and the programs that read it disagree on the details, so the tree
//! only distinguishes what they agree on: comments, section headers, and entries. Everything else
//! (ex. the values of entries, which some readers unquote or split at an inline comment) is kept as
//! the text it was written as.

use std::ops::Range;

/// A parsed INI file.
pub struct Document<'a> {
  pub items: Vec<Item<'a>>,
}

/// A comment, section header or entry, along with any lines that continue it.
pub struct Item<'a> {
  /// The text of the item's lines in the source, from the start of its first line (including the
  /// indentation) to the end of its last line (excluding the line break).
  pub range: Range<usize>,
  /// Whether there are blank lines between this item and the one before it.
  pub blank_line_before: bool,
  /// Whether the item is left as it was written, being below a `dprint-ignore` comment or in a
  /// section whose header is.
  pub ignored: bool,
  pub kind: ItemKind<'a>,
}

pub enum ItemKind<'a> {
  Comment(Comment<'a>),
  SectionHeader(SectionHeader<'a>),
  Entry(Entry<'a>),
}

/// A line starting with `;` or `#`.
pub struct Comment<'a> {
  pub indent: &'a str,
  /// The text from the `;` or `#` to the end of the line.
  pub text: &'a str,
}

impl Comment<'_> {
  /// Whether this is a `dprint-ignore-file` comment, which leaves the whole file as it is.
  pub fn is_ignore_file(&self) -> bool {
    is_directive(self.text, "dprint-ignore-file")
  }

  /// Whether this is a `dprint-ignore` comment, which leaves the item below it as it is, or the
  /// whole section when that item is a section header.
  pub fn is_ignore(&self) -> bool {
    is_directive(self.text, "dprint-ignore")
  }
}

/// A line starting with `[`, like `[section]` or `[remote "origin"]`.
pub struct SectionHeader<'a> {
  pub indent: &'a str,
  /// The text from the `[` to the end of the line.
  pub text: &'a str,
}

/// A line that isn't a comment or a section header, along with the lines that continue its value.
pub struct Entry<'a> {
  pub indent: &'a str,
  pub kind: EntryKind<'a>,
  pub continuation: Vec<ContinuationLine<'a>>,
}

pub enum EntryKind<'a> {
  /// A `key = value` pair. Both are trimmed, and the value may be empty.
  KeyValue { key: &'a str, value: &'a str },
  /// A line that's written as it is: a key without a value (ex. `skip-networking`), a directive
  /// (ex. `!include file.ini`), or a line that's likely a list of `name=value` pairs rather than a
  /// key and a value (ex. an Ansible inventory's `web1 ansible_host=10.0.0.1`), an operator
  /// like `+=` or `==` that a space would split, or a value starting with a `;` or `#` right after
  /// the `=` (ex. `color=#ff0000`), which a space would make an inline comment for some readers.
  Text(&'a str),
}

/// A line that's part of the value of the entry above it.
pub enum ContinuationLine<'a> {
  /// A blank line between lines of a value written over multiple lines.
  Blank,
  /// A line indented further than its entry. Readers like Python's `configparser` read it as
  /// another line of the entry's value, unless it's a comment.
  Indented { indent: &'a str, text: &'a str },
  /// A comment between the lines of a value, indented no further than the entry.
  Comment(Comment<'a>),
  /// The line after one ending in a backslash, which readers like Git and systemd join to it.
  /// Kept exactly as written, since its whitespace may be part of the value. Those readers take
  /// precedence here over the likes of `configparser`, which instead reads it by how far it's
  /// indented compared to the entry.
  Escaped(&'a str),
}

fn is_directive(comment_text: &str, directive: &str) -> bool {
  let text = comment_text[1..].trim_start_matches([' ', '\t']);
  // most comments aren't directives, which their first letter already tells
  if text.as_bytes().first() != directive.as_bytes().first() {
    return false;
  }
  match text.strip_prefix(directive) {
    Some(rest) => rest.is_empty() || rest.starts_with([' ', '\t']),
    None => false,
  }
}
