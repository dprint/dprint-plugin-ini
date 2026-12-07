use super::configuration::Configuration;
use super::configuration::resolve_config;

use dprint_core::configuration::ConfigKeyMap;
use dprint_core::configuration::GlobalConfiguration;
use dprint_core::generate_plugin_code;
use dprint_core::plugins::CheckConfigUpdatesMessage;
use dprint_core::plugins::ConfigChange;
use dprint_core::plugins::FileMatchingInfo;
use dprint_core::plugins::FormatError;
use dprint_core::plugins::FormatResult;
use dprint_core::plugins::PluginInfo;
use dprint_core::plugins::PluginResolveConfigurationResult;
use dprint_core::plugins::SyncFormatRequest;
use dprint_core::plugins::SyncHostFormatRequest;
use dprint_core::plugins::SyncPluginHandler;
use dprint_core::plugins::format_file_bytes_as_text;

/// Extensions of files that are written in INI.
///
/// Formats that only look like INI (ex. Java's `.properties`) and ones that are too often
/// something else (ex. `.cfg` or `.conf`) are left for users to add to `"associations"`.
const FILE_EXTENSIONS: &[&str] = &["ini", "cnf", "editorconfig", "gitconfig", "lektorproject"];

/// Names of files without an INI extension that are written in INI.
const FILE_NAMES: &[&str] = &[
  ".coveragerc",
  ".editorconfig",
  ".flake8",
  ".gitconfig",
  ".gitmodules",
  ".npmrc",
  ".pylintrc",
  ".shellcheckrc",
  "buildozer.spec",
  "gitconfig",
  "pylintrc",
  "setup.cfg",
  "vlcrc",
];

struct IniPluginHandler;

impl SyncPluginHandler<Configuration> for IniPluginHandler {
  fn resolve_config(
    &mut self,
    config: ConfigKeyMap,
    global_config: &GlobalConfiguration,
  ) -> PluginResolveConfigurationResult<Configuration> {
    let result = resolve_config(config, global_config);
    PluginResolveConfigurationResult {
      config: result.config,
      diagnostics: result.diagnostics,
      file_matching: FileMatchingInfo {
        file_extensions: FILE_EXTENSIONS.iter().map(|e| e.to_string()).collect(),
        file_names: FILE_NAMES.iter().map(|n| n.to_string()).collect(),
        additive: false,
      },
    }
  }

  fn check_config_updates(&self, _message: CheckConfigUpdatesMessage) -> Result<Vec<ConfigChange>, FormatError> {
    Ok(Vec::new())
  }

  fn plugin_info(&mut self) -> PluginInfo {
    let version = env!("CARGO_PKG_VERSION").to_string();
    PluginInfo {
      name: env!("CARGO_PKG_NAME").to_string(),
      version: version.clone(),
      config_key: "ini".to_string(),
      help_url: "https://dprint.dev/plugins/ini".to_string(),
      config_schema_url: format!(
        "https://plugins.dprint.dev/dprint/dprint-plugin-ini/{}/schema.json",
        version
      ),
      update_url: Some("https://plugins.dprint.dev/dprint/dprint-plugin-ini/latest.json".to_string()),
      supports_range_formatting: true,
      skip_stable_format: false,
    }
  }

  fn license_text(&mut self) -> String {
    std::str::from_utf8(include_bytes!("../LICENSE")).unwrap().into()
  }

  fn format(
    &mut self,
    request: SyncFormatRequest<Configuration>,
    _format_with_host: impl FnMut(SyncHostFormatRequest) -> FormatResult,
  ) -> FormatResult {
    format_file_bytes_as_text(request.file_bytes, request.range, |file_text, range| {
      match range {
        Some(range) => crate::format_text_range(request.file_path, &file_text, range, request.config),
        None => crate::format_text(request.file_path, &file_text, request.config),
      }
      .map_err(FormatError::new)
    })
  }
}

generate_plugin_code!(IniPluginHandler, IniPluginHandler);
