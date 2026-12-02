use dprint_core::configuration::ConfigKeyMap;
use dprint_core::configuration::ConfigKeyValue;
use dprint_core::configuration::GlobalConfiguration;
use dprint_core::configuration::NewLineKind;

use super::*;

/// Formatting configuration builder.
///
/// # Example
///
/// ```
/// use dprint_plugin_ini::configuration::*;
///
/// let config = ConfigurationBuilder::new()
///     .indent_entries(IndentKind::Always)
///     .build();
/// ```
#[derive(Default)]
pub struct ConfigurationBuilder {
  pub(super) config: ConfigKeyMap,
  global_config: Option<GlobalConfiguration>,
}

impl ConfigurationBuilder {
  /// Constructs a new configuration builder.
  pub fn new() -> ConfigurationBuilder {
    ConfigurationBuilder::default()
  }

  /// Gets the final configuration that can be used to format a file.
  pub fn build(&self) -> Configuration {
    match &self.global_config {
      Some(global_config) => resolve_config(self.config.clone(), global_config).config,
      None => resolve_config(self.config.clone(), &GlobalConfiguration::default()).config,
    }
  }

  /// Set the global configuration.
  pub fn global_config(&mut self, global_config: GlobalConfiguration) -> &mut Self {
    self.global_config = Some(global_config);
    self
  }

  /// Whether to use tabs (true) or spaces (false).
  ///
  /// Default: `false`
  pub fn use_tabs(&mut self, value: bool) -> &mut Self {
    self.insert("useTabs", value.into())
  }

  /// The number of columns for an indent.
  ///
  /// Default: `2`
  pub fn indent_width(&mut self, value: u8) -> &mut Self {
    self.insert("indentWidth", (value as i32).into())
  }

  /// The kind of newline to use.
  ///
  /// Default: `NewLineKind::LineFeed`
  pub fn new_line_kind(&mut self, value: NewLineKind) -> &mut Self {
    self.insert("newLineKind", value.to_string().into())
  }

  /// Whether to indent the entries of a section a level in from its header.
  ///
  /// Default: `IndentKind::Maintain`
  pub fn indent_entries(&mut self, value: IndentKind) -> &mut Self {
    self.insert("indentEntries", value.to_string().into())
  }

  /// Whether to write a space on either side of the `=` of an entry.
  ///
  /// Default: `true`
  pub fn space_surrounding_equals(&mut self, value: bool) -> &mut Self {
    self.insert("spaceSurroundingEquals", value.into())
  }

  /// Whether to line up the `=` of consecutive entries.
  ///
  /// Default: `false`
  pub fn align_entries(&mut self, value: bool) -> &mut Self {
    self.insert("alignEntries", value.into())
  }

  /// Whether to add a space after the `;` or `#` that starts a comment.
  ///
  /// Default: `false`
  pub fn comment_force_leading_space(&mut self, value: bool) -> &mut Self {
    self.insert("comment.forceLeadingSpace", value.into())
  }

  /// Sets a configuration value by its name.
  pub fn insert(&mut self, name: &str, value: ConfigKeyValue) -> &mut Self {
    self.config.insert(String::from(name), value);
    self
  }
}

#[cfg(test)]
mod tests {
  use dprint_core::configuration::NewLineKind;

  use super::*;

  #[test]
  fn check_all_values_set() {
    let mut config = ConfigurationBuilder::new();
    config
      .new_line_kind(NewLineKind::CarriageReturnLineFeed)
      .use_tabs(true)
      .indent_width(4)
      .indent_entries(IndentKind::Always)
      .space_surrounding_equals(false)
      .align_entries(true)
      .comment_force_leading_space(true);

    let inner_config = config.config.clone();
    assert_eq!(inner_config.len(), 7);
    let diagnostics = resolve_config(inner_config, &GlobalConfiguration::default()).diagnostics;
    assert_eq!(diagnostics.len(), 0);
  }
}
