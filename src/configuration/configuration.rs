use std::path::Path;

use dprint_core::configuration::NewLineKind;
use dprint_core::configuration::ParseConfigurationError;
use dprint_core::generate_str_to_from;
use serde::Deserialize;
use serde::Serialize;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Configuration {
  /// Whether to indent with tabs. When it isn't set, files written by git (ex. `.gitconfig`) are
  /// indented with tabs, like git writes them, and other files follow the global `useTabs`.
  pub use_tabs: Option<bool>,
  pub indent_width: u8,
  pub new_line_kind: NewLineKind,
  pub indent_entries: IndentKind,
  pub space_surrounding_equals: bool,
  pub align_entries: bool,
  #[serde(rename = "comment.forceLeadingSpace")]
  pub comment_force_leading_space: bool,
  /// The global `useTabs`, which only applies to files that git doesn't write, since git keeps
  /// writing tabs to those whatever a project's other files use.
  #[serde(skip)]
  pub(crate) global_use_tabs: bool,
}

impl Configuration {
  /// Whether to indent the file with tabs: `use_tabs` or, when it isn't set, tabs for a file that
  /// git writes and the global `useTabs` for any other file.
  pub fn use_tabs_for(&self, file_path: &Path) -> bool {
    self
      .use_tabs
      .unwrap_or_else(|| self.global_use_tabs || is_written_by_git(file_path))
  }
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

/// Whether git writes the file, indenting its entries with tabs (ex. `git config --global`
/// writing `.gitconfig` or `git submodule add` writing `.gitmodules`).
fn is_written_by_git(file_path: &Path) -> bool {
  let Some(file_name) = file_path.file_name().and_then(|name| name.to_str()) else {
    return false;
  };
  let is_repo_config = file_name == "config"
    && file_path
      .parent()
      .and_then(|parent| parent.file_name())
      .is_some_and(|name| name == ".git");
  is_repo_config
    || matches!(file_name, ".gitconfig" | "gitconfig" | ".gitmodules")
    || file_path.extension().is_some_and(|extension| extension == "gitconfig")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn detects_files_written_by_git() {
    for path in [
      ".gitconfig",
      "/home/user/.gitconfig",
      "/etc/gitconfig",
      "repo/.gitmodules",
      "repo/.git/config",
      "shared.gitconfig",
    ] {
      assert!(is_written_by_git(Path::new(path)), "{path}");
    }
    for path in ["file.ini", "config", "repo/config", ".editorconfig", "gitconfig.ini"] {
      assert!(!is_written_by_git(Path::new(path)), "{path}");
    }
  }
}
