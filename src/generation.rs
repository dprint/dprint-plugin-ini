use std::ops::Range;

use unicode_width::UnicodeWidthStr;

use crate::ast::*;
use crate::configuration::Configuration;
use crate::configuration::IndentKind;

/// Formats each item of the document, giving the text of its lines joined by `\n`.
///
/// Items are formatted independently of the blank lines around them, which is what lets a range of
/// them be formatted on their own. An item below a `dprint-ignore` comment, or in a section whose
/// header is, is written as it was.
pub fn generate_items(document: &Document, source: &str, config: &Configuration, use_tabs: bool) -> ItemTexts {
  let ignored = ignored_items(&document.items);
  let indent_unit = if use_tabs {
    "\t".to_string()
  } else {
    " ".repeat(config.indent_width as usize)
  };
  let context = Context {
    items: &document.items,
    source,
    config,
    // the lines of a value must be indented further than their entry, even without an indent width
    value_indent_unit: if indent_unit.is_empty() {
      " "
    } else {
      indent_unit.as_str()
    },
    key_widths: if config.align_entries {
      aligned_key_widths(&document.items, &ignored)
    } else {
      vec![0; document.items.len()]
    },
    margin_comments: margin_comments_before_headers(&document.items),
    ignored: &ignored,
  };
  let section_indents = section_indents(&document.items, config.indent_entries);
  // the items usually format to about as long as they were, plus the spaces around an `=`
  let mut texts = ItemTexts {
    text: String::with_capacity(source.len() + document.items.len() * 2),
    ranges: Vec::with_capacity(document.items.len()),
    ignored: Vec::new(),
  };
  for (index, is_indented) in section_indents.into_iter().enumerate() {
    let indent = if is_indented { indent_unit.as_str() } else { "" };
    let start = texts.text.len();
    context.generate_item(&mut texts.text, index, Indent::Section(indent));
    texts.ranges.push(start..texts.text.len());
  }

  // the line after one ending in a backslash is kept as it is for the readers that join the two,
  // which can leave the readers that don't (ex. Python's `configparser`) reading a re-indented line
  // as part of the value above it, so a section where that happens keeps its indentation
  for section in sections(&document.items) {
    // the lines between the items are blank, so a section whose items are as they were reads the same
    if section
      .clone()
      .all(|index| texts[index] == source[document.items[index].range.clone()])
    {
      continue;
    }
    let original = &source[document.items[section.start].range.start..document.items[section.end - 1].range.end];
    let formatted = section.clone().flat_map(|index| texts[index].lines());
    if !continuation_lines(original.lines()).eq(continuation_lines(formatted)) {
      for index in section {
        let start = texts.text.len();
        context.generate_item(&mut texts.text, index, Indent::Original);
        texts.ranges[index] = start..texts.text.len();
      }
    }
  }
  texts.ignored = ignored;
  texts
}

/// The formatted text of each item, all in one string.
pub struct ItemTexts {
  text: String,
  ranges: Vec<Range<usize>>,
  ignored: Vec<bool>,
}

impl ItemTexts {
  pub fn iter(&self) -> impl Iterator<Item = &str> {
    self.ranges.iter().map(|range| &self.text[range.clone()])
  }

  /// Whether the item is written as it was, being below a `dprint-ignore` comment or in a section
  /// whose header is.
  pub fn is_ignored(&self, index: usize) -> bool {
    is_ignored(&self.ignored, index)
  }
}

impl std::ops::Index<usize> for ItemTexts {
  type Output = str;

  fn index(&self, index: usize) -> &str {
    &self.text[self.ranges[index].clone()]
  }
}

/// Where to indent the lines of an item.
#[derive(Clone, Copy)]
enum Indent<'a> {
  /// At the indentation of the entries of its section, with the lines of a value a level further.
  Section(&'a str),
  /// Where each line was written.
  Original,
}

struct Context<'a> {
  items: &'a [Item<'a>],
  source: &'a str,
  config: &'a Configuration,
  value_indent_unit: &'a str,
  key_widths: Vec<usize>,
  margin_comments: Vec<bool>,
  ignored: &'a [bool],
}

impl Context<'_> {
  fn generate_item(&self, text: &mut String, index: usize, indent: Indent) {
    if is_ignored(self.ignored, index) {
      push_source_lines(text, &self.source[self.items[index].range.clone()]);
      return;
    }
    match &self.items[index].kind {
      ItemKind::Comment(comment) => {
        let indent = match indent {
          Indent::Section(_) if self.margin_comments[index] => "",
          Indent::Section(indent) => indent,
          Indent::Original => comment.indent,
        };
        write_comment(text, indent, comment, self.config);
      }
      ItemKind::SectionHeader(header) => text.push_str(header.text),
      ItemKind::Entry(entry) => self.write_entry(text, indent, entry, self.key_widths[index]),
    }
  }

  fn write_entry(&self, text: &mut String, indent: Indent, entry: &Entry, key_width: usize) {
    let entry_indent = match indent {
      Indent::Section(indent) => indent,
      Indent::Original => entry.indent,
    };
    text.push_str(entry_indent);
    match &entry.kind {
      EntryKind::KeyValue { key, value } => {
        text.push_str(key);
        for _ in key.width()..key_width {
          text.push(' ');
        }
        // without spaces, a key with a space in it would read like a list of `name=value` pairs
        // (see `EntryKind::Text`)
        let spaced = self.config.space_surrounding_equals || key.contains([' ', '\t']);
        if spaced && !key.is_empty() {
          text.push(' ');
        }
        text.push('=');
        if spaced && !value.is_empty() {
          text.push(' ');
        }
        text.push_str(value);
      }
      EntryKind::Text(line) => text.push_str(line),
    }

    // the indentation of the value's lines past the indentation they all share
    let shared_indent = entry
      .continuation
      .iter()
      .filter_map(|line| match line {
        ContinuationLine::Indented { indent, .. } => Some(*indent),
        _ => None,
      })
      .reduce(shared_prefix)
      .unwrap_or("");
    for line in &entry.continuation {
      text.push('\n');
      match line {
        ContinuationLine::Blank => {}
        ContinuationLine::Indented {
          indent: line_indent,
          text: line_text,
        } => {
          match indent {
            Indent::Section(_) => {
              text.push_str(entry_indent);
              text.push_str(self.value_indent_unit);
              text.push_str(&line_indent[shared_indent.len()..]);
            }
            Indent::Original => text.push_str(line_indent),
          }
          text.push_str(line_text);
        }
        ContinuationLine::Comment(comment) => {
          let comment_indent = match indent {
            Indent::Section(_) => entry_indent,
            Indent::Original => comment.indent,
          };
          write_comment(text, comment_indent, comment, self.config);
        }
        ContinuationLine::Escaped(line_text) => text.push_str(line_text),
      }
    }
  }
}

fn write_comment(text: &mut String, indent: &str, comment: &Comment, config: &Configuration) {
  text.push_str(indent);
  let marker = &comment.text[..1];
  let rest = &comment.text[1..];
  text.push_str(marker);
  // a line of `;;;;` or `####` (ex. the banners of `php.ini`) is left as it is
  if config.comment_force_leading_space && !rest.is_empty() && !rest.starts_with([' ', '\t', ';', '#']) {
    text.push(' ');
  }
  text.push_str(rest);
}

/// Whether each item is written as it was: the item below a `dprint-ignore` comment, or all of the
/// items of a section when that item is its header.
///
/// Empty when there are no `dprint-ignore` comments, as in most files, so that they don't allocate
/// for it (see `is_ignored`).
fn ignored_items(items: &[Item]) -> Vec<bool> {
  let mut ignored = Vec::new();
  for (index, item) in items.iter().enumerate() {
    let ItemKind::Comment(comment) = &item.kind else {
      continue;
    };
    let Some(next) = items.get(index + 1).filter(|_| comment.is_ignore()) else {
      continue;
    };
    let start = index + 1;
    let end = match next.kind {
      ItemKind::SectionHeader(_) => items[start + 1..]
        .iter()
        .position(|item| matches!(item.kind, ItemKind::SectionHeader(_)))
        .map(|position| start + 1 + position)
        .unwrap_or(items.len()),
      _ => start + 1,
    };
    if ignored.is_empty() {
      ignored = vec![false; items.len()];
    }
    ignored[start..end].fill(true);
  }
  ignored
}

/// Whether the item is written as it was, by the result of `ignored_items`.
fn is_ignored(ignored: &[bool], index: usize) -> bool {
  ignored.get(index).copied().unwrap_or(false)
}

/// Whether the entries and comments of each item's section are indented.
fn section_indents(items: &[Item], indent_entries: IndentKind) -> Vec<bool> {
  let mut indents = vec![false; items.len()];
  let mut index = 0;
  while index < items.len() {
    let ItemKind::SectionHeader(header) = &items[index].kind else {
      // the items above the first section header are never indented
      index += 1;
      continue;
    };
    let end = items[index + 1..]
      .iter()
      .position(|item| matches!(item.kind, ItemKind::SectionHeader(_)))
      .map(|position| index + 1 + position)
      .unwrap_or(items.len());
    let section_items = &items[index + 1..end];
    let indented = match indent_entries {
      IndentKind::Always => true,
      IndentKind::Never => false,
      // the first entry decides, or the first comment when there are no entries
      IndentKind::Maintain => section_items
        .iter()
        .find_map(|item| match &item.kind {
          ItemKind::Entry(entry) => Some(entry.indent),
          _ => None,
        })
        .or_else(|| {
          section_items.iter().find_map(|item| match &item.kind {
            ItemKind::Comment(comment) => Some(comment.indent),
            _ => None,
          })
        })
        .is_some_and(|indent| indent.len() > header.indent.len()),
    };
    indents[index + 1..end].fill(indented);
    index = end;
  }
  indents
}

/// Whether each item is a comment written at the margin directly above a section header (allowing
/// other comments in between), where it describes the section below it rather than belonging to the
/// one it's in.
fn margin_comments_before_headers(items: &[Item]) -> Vec<bool> {
  let mut result = vec![false; items.len()];
  // whether the items from the next one on are comments that reach a section header without a blank
  // line between them
  let mut reaches_header = false;
  for (index, item) in items.iter().enumerate().rev() {
    if let ItemKind::Comment(comment) = &item.kind {
      result[index] = comment.indent.is_empty() && reaches_header;
    }
    reaches_header = !item.blank_line_before
      && match item.kind {
        ItemKind::SectionHeader(_) => true,
        ItemKind::Comment(_) => reaches_header,
        ItemKind::Entry(_) => false,
      };
  }
  result
}

/// The width to pad the key of each entry to so that the `=` of consecutive entries line up.
///
/// A blank line or a section header ends a run of consecutive entries, while a comment doesn't. An
/// entry without a key is left out, since padding it would indent it, and an indented line reads
/// as part of the value above it. So is an ignored entry, which is written as it was.
fn aligned_key_widths(items: &[Item], ignored: &[bool]) -> Vec<usize> {
  let mut widths = vec![0; items.len()];
  let mut run_start = 0;
  for index in 0..=items.len() {
    let ends_run = items
      .get(index)
      .is_none_or(|item| item.blank_line_before || matches!(item.kind, ItemKind::SectionHeader(_)));
    if ends_run {
      let run = &mut widths[run_start..index];
      let width = run.iter().copied().max().unwrap_or(0);
      for key_width in run.iter_mut().filter(|key_width| **key_width > 0) {
        *key_width = width;
      }
      run_start = index;
    }
    if let Some(Item {
      kind: ItemKind::Entry(Entry {
        kind: EntryKind::KeyValue { key, .. },
        ..
      }),
      ..
    }) = items.get(index)
      && !is_ignored(ignored, index)
    {
      widths[index] = key.width();
    }
  }
  widths
}

/// The ranges of the items of each section, from its header to the item before the next one, along
/// with the items above the first section header.
fn sections(items: &[Item]) -> Vec<Range<usize>> {
  let mut sections = Vec::new();
  let mut start = 0;
  for (index, item) in items.iter().enumerate() {
    if matches!(item.kind, ItemKind::SectionHeader(_)) && index > start {
      sections.push(start..index);
      start = index;
    }
  }
  if start < items.len() {
    sections.push(start..items.len());
  }
  sections
}

/// Whether each line that isn't blank or a comment continues the value above it, the way Python's
/// `configparser` reads them: when it's indented further than the entry the value belongs to.
fn continuation_lines<'a>(lines: impl Iterator<Item = &'a str>) -> impl Iterator<Item = bool> {
  let mut in_entry = false;
  let mut entry_indent = 0;
  lines.filter_map(move |line| {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with([';', '#']) {
      return None;
    }
    let indent = line.chars().take_while(|c| c.is_whitespace()).count();
    if in_entry && indent > entry_indent {
      return Some(true);
    }
    entry_indent = indent;
    in_entry = !is_configparser_section_header(trimmed);
    Some(false)
  })
}

/// Whether `configparser` reads the line as a section header: a `[` followed by at least one
/// character and a `]`, with anything after the last `]` (ex. `[s] ; comment`) ignored.
fn is_configparser_section_header(trimmed: &str) -> bool {
  trimmed.starts_with('[') && trimmed.rfind(']').is_some_and(|index| index > 1)
}

/// Pushes the lines of the source, separated by `\n` whatever line endings they were written with.
fn push_source_lines(text: &mut String, source: &str) {
  // `memchr` searches many bytes at a time, which std's `char` searches don't in wasm
  if memchr::memchr(b'\r', source.as_bytes()).is_none() {
    text.push_str(source);
    return;
  }
  let mut start = 0;
  for end in memchr::memchr_iter(b'\n', source.as_bytes()).chain([source.len()]) {
    if start > 0 {
      text.push('\n');
    }
    let line = &source[start..end];
    text.push_str(line.strip_suffix('\r').unwrap_or(line));
    start = end + 1;
  }
}

fn shared_prefix<'a>(a: &'a str, b: &'a str) -> &'a str {
  let len = a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count();
  &a[..len]
}
