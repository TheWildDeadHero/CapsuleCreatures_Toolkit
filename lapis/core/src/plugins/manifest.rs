//! A plugin's own manifest: plugin.json in its folder.

use std::path::{Path, PathBuf};

use super::versions;
use crate::compilers::manifest_paths::resolved;
use crate::error::{Outcome, StudioError, system_reason};
use crate::json::{self, Json, repr, repr_text};
use crate::refuse;

/// The manifest's file in a plugin's folder.
pub const MANIFEST_FILE: &str = "plugin.json";

/// The first number of the plugin interface with connectors.
pub const CONNECTOR_API: i64 = 3;

/// The numbers of the plugin interface whose connectors this engine runs.
const CONNECTOR_APIS: [i64; 2] = [CONNECTOR_API, 4];

/// The manifest's schema.
const PLUGIN_SCHEMA: &str = "capsule.plugin/1";

/// Every key a manifest can have.
const KEYS: [&str; 11] = [
   "schema",
   "id",
   "version",
   "api",
   "requires",
   "extension",
   "connector",
   "pure_python_deps",
   "title",
   "cli",
   "editor",
];

/// The keys of what a plugin requires.
const REQUIRED_KEYS: [&str; 2] = ["capsule_studio", "plugins"];

/// Any version: only to see whether a requirement can be read.
const ANY_VERSION: &str = "2000.01.01.0000";

/// A plugin's manifest.
#[derive(Clone, Debug)]
pub struct PluginInfo {
   /// The plugin's folder.
   pub folder: PathBuf,
   /// Its id: dotted words in small letters.
   pub id: String,
   /// The number of the plugin interface it was written for.
   pub api: i64,
   /// The versions of the Studio it works with.
   pub studio: Option<String>,
   /// The plugins it needs.
   pub plugins: Vec<String>,
   /// Whether it adds something to the editor.
   pub has_extension: bool,
   /// The module of its connector.
   pub connector: Option<String>,
   /// The packages it brings along.
   pub wheels: Vec<String>,
   /// Its title.
   pub title: String,
}

/// What the engine's build reads of a plugin with a connector. It is less strict than the editor.
#[derive(Clone, Debug)]
pub struct ConnectorInfo {
   /// The plugin's folder.
   pub folder: PathBuf,
   /// Its id.
   pub id: String,
   /// The module of its connector.
   pub module: String,
   /// The packages it brings along.
   pub wheels: Vec<String>,
   /// Its title.
   pub title: String,
}

/// A manifest's data.
fn data_in(path: &Path) -> Outcome<Json> {
   let at = path.display();
   let text = std::fs::read_to_string(path)
      .map_err(|e| StudioError::new(format!("{at}: cannot read ({})", system_reason(&e))))?;
   json::parse(&text).map_err(|e| StudioError::new(format!("{at}: {e}")))
}

impl ConnectorInfo {
   /// Reads the manifest in a plugin's folder; nothing when the plugin has no connector.
   pub fn read(folder: &Path) -> Outcome<Option<Self>> {
      let folder = resolved(folder);
      let path = folder.join(MANIFEST_FILE);
      let at = path.display();
      let data = data_in(&path)?;

      if data.text("schema") != Some(PLUGIN_SCHEMA) {
         refuse!("{at}: schema must be {PLUGIN_SCHEMA}");
      }

      let Some(id) = data.text("id").filter(|id| is_plugin_id(id)) else {
         refuse!("{at}: id must be reverse-domain style (e.g. \"acme.party_moods\")");
      };
      let Some(connector) = data.given("connector") else {
         return Ok(None);
      };
      let Some(module) = connector.text("module").filter(|module| !module.is_empty()) else {
         refuse!("{at}: connector is {{\"module\": \"package.module\"}}");
      };
      let api = data.get("api").unwrap_or(&Json::Null);

      if !api.as_integer().is_some_and(|api| CONNECTOR_APIS.contains(&api)) {
         refuse!(
            "plugin {id}: has a connector for plugin API {}; this engine runs connectors for API {}",
            repr(api),
            CONNECTOR_APIS.map(|api| api.to_string()).join(", ")
         );
      }

      let title = data.get("title").filter(|title| title.is_true()).map(json::plain);
      Ok(Some(Self {
         id: id.to_string(),
         module: module.to_string(),
         wheels: texts(data.get("pure_python_deps")).unwrap_or_default(),
         title: title.unwrap_or_else(|| id.to_string()),
         folder,
      }))
   }
}

/// Whether a text is a plugin's id: at least two dotted words of small letters, digits and "_".
pub fn is_plugin_id(text: &str) -> bool {
   let is_word = |word: &str| {
      word.starts_with(|c: char| c.is_ascii_lowercase())
         && word
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
   };
   text.contains('.') && text.split('.').all(is_word)
}

/// The texts of a list; nothing when it is no list of texts.
fn texts(value: Option<&Json>) -> Option<Vec<String>> {
   match value {
      None => Some(Vec::new()),
      Some(value) => value
         .as_array()?
         .iter()
         .map(|own| own.as_text().map(str::to_string))
         .collect(),
   }
}

/// The module a part of the manifest names.
fn module_of(data: &Json, key: &str, at: &str) -> Outcome<Option<String>> {
   let Some(part) = data.given(key) else {
      return Ok(None);
   };
   let is_alone = part.as_object().is_some_and(|own| own.len() == 1);

   match part.text("module").filter(|_| is_alone) {
      Some(module) => Ok(Some(module.to_string())),
      None => refuse!("{at}: {key} is {{\"module\": \"package.module\"}}"),
   }
}

impl PluginInfo {
   /// Reads the manifest in a plugin's folder.
   pub fn read(folder: &Path) -> Outcome<Self> {
      let path = folder.join(MANIFEST_FILE);
      let at = path.display();
      let data = data_in(&path)?;
      Self::checked(folder, &data, &at.to_string())
   }

   fn checked(folder: &Path, data: &Json, at: &str) -> Outcome<Self> {
      let Some(entries) = data.as_object() else {
         refuse!("{at}: expected an object");
      };
      let mut unknown: Vec<&str> = entries
         .keys()
         .map(String::as_str)
         .filter(|key| !KEYS.contains(key))
         .collect();
      unknown.sort_unstable();

      if !unknown.is_empty() {
         refuse!("{at}: unknown key(s) {}", unknown.join(", "));
      }

      if data.text("schema") != Some(PLUGIN_SCHEMA) {
         refuse!("{at}: schema must be {}", repr_text(PLUGIN_SCHEMA));
      }

      let Some(id) = data.text("id").filter(|id| is_plugin_id(id)) else {
         let found = data.get("id").map_or("None".to_string(), repr);
         refuse!("{at}: id must be reverse-domain style (e.g. \"acme.day_cycle\"), got {found}");
      };
      versions::check(data.get("version")).map_err(|e| StudioError::new(format!("{at}: {e}")))?;
      let Some(api) = data.integer("api").filter(|api| *api >= 1) else {
         refuse!("{at}: api must be the plugin API number (an integer)");
      };
      let nothing = Json::object([]);
      let required = data.get("requires").unwrap_or(&nothing);
      let is_known = |own: &json::JsonObject| own.keys().all(|key| REQUIRED_KEYS.contains(&key.as_str()));

      if !required.as_object().is_some_and(is_known) {
         refuse!("{at}: requires holds capsule_studio and plugins");
      }

      let studio = match required.get("capsule_studio") {
         None => None,
         Some(given) => {
            let given = given.as_text().unwrap_or_default();
            versions::satisfies(ANY_VERSION, given)
               .map_err(|e| StudioError::new(format!("{at}: requires.capsule_studio: {e}")))?;
            Some(given.to_string())
         }
      };
      let Some(plugins) = texts(required.get("plugins")).filter(|own| own.iter().all(|id| is_plugin_id(id)))
      else {
         refuse!("{at}: requires.plugins lists plugin ids");
      };
      let extension = module_of(data, "extension", at)?;
      let connector = module_of(data, "connector", at)?;

      if extension.is_none() && connector.is_none() {
         refuse!("{at}: a plugin has an extension, a connector, or both");
      }

      let Some(wheels) = texts(data.get("pure_python_deps")) else {
         refuse!("{at}: pure_python_deps lists wheel file names");
      };

      if data.given("cli").is_some() {
         refuse!(
            "{at}: cli (a short command name) is for the studio's own extensions; other plugins' commands run as \
             'capsule-studio {id} COMMAND'"
         );
      }

      let title = data.get("title").filter(|title| title.is_true()).map(json::plain);
      Ok(Self {
         folder: resolved(folder),
         id: id.to_string(),
         api,
         studio,
         plugins,
         has_extension: extension.is_some(),
         connector,
         wheels,
         title: title.unwrap_or_else(|| id.to_string()),
      })
   }
}
