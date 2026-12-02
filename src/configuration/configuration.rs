use dprint_core::configuration::NewLineKind;
use dprint_core::configuration::ParseConfigurationError;
use dprint_core::generate_str_to_from;
use serde::Deserialize;
use serde::Serialize;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Configuration {
  pub use_tabs: bool,
  pub indent_width: u8,
  pub new_line_kind: NewLineKind,
  pub indent_entries: IndentKind,
  pub space_surrounding_equals: bool,
  pub align_entries: bool,
  #[serde(rename = "comment.forceLeadingSpace")]
  pub comment_force_leading_space: bool,
}

/// Whether the entries of a section are indented.
#[derive(Clone, PartialEq, Eq, Debug, Copy, Serialize, Deserialize)]
pub enum IndentKind {
  /// Indents the entries of a section when its first entry was written indented.
  #[serde(rename = "maintain")]
  Maintain,
  /// Always indents.
  #[serde(rename = "always")]
  Always,
  /// Never indents.
  #[serde(rename = "never")]
  Never,
}

generate_str_to_from![IndentKind, [Maintain, "maintain"], [Always, "always"], [Never, "never"]];
