//! The two manifests of a battle and its ruleset, and the placeholders of the game's scripts.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::compilers::battle::common::{Lookups, Names};
use crate::compilers::battle::manifest::{
   RULESET_KEY, STRUCTURE_KEYS, Sources, file_name, merge, read_json, read_parts, without_extensions,
};
use crate::compilers::field_placeholders::FieldPlaceholders;
use crate::compilers::manifest_paths::resolved;
use crate::compilers::ruleset::contract;
use crate::compilers::script::battle_data::named_record_roles;
use crate::compilers::text_encoder::{BATTLE_PLACEHOLDERS, CodePage, Placeholders};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, load};
use crate::refuse;

/// The lists every battle has, with the most entries of each.
pub(super) const LISTS: [(&str, usize); 12] = [
   ("types", 32),
   ("categories", 4),
   ("statuses", 63),
   ("weathers", 255),
   ("moves", 0xFFFE),
   ("passives", 255),
   ("items", 0xFFFE),
   ("traits", 32),
   ("species", 0xFFFE),
   ("formats", 255),
   ("presenters", 254),
   ("parties", 0xFFFE),
];

/// The lists that may not be empty, with what each holds.
pub(super) const NEEDED_LISTS: [(&str, &str); 3] = [
   ("types", "type"),
   ("formats", "format"),
   ("categories", "move category"),
];

/// The manifests of a battle and where messages say they are.
pub(super) struct Manifests {
   pub(super) merged: Json,
   pub(super) ruleset: Json,
   pub(super) ruleset_name: String,
   pub(super) folder: PathBuf,
   pub(super) at: String,
   pub(super) structure_at: String,
}

impl Manifests {
   pub(super) fn load(path: &Path, sources: &Sources<'_>, files: &mut Vec<PathBuf>) -> Outcome<Self> {
      let path = resolved(path);
      let parts = read_parts(&path, sources)?;
      files.extend([path.clone(), parts.structure_path.clone()]);
      let merged = without_extensions(merge(parts.battle, parts.structure));
      let folder = path.parent().unwrap_or(Path::new("")).to_path_buf();
      let Some(name) = merged.text(RULESET_KEY) else {
         let at = file_name(&path);
         refuse!("{at}: ruleset must name a {} file", contract::SCHEMA);
      };
      let ruleset_path = resolved(&folder.join(name));
      let ruleset = read_json(&ruleset_path, sources)?;
      let ruleset_name = file_name(&ruleset_path);
      files.push(ruleset_path);
      Ok(Self {
         ruleset,
         ruleset_name,
         folder,
         at: file_name(&path),
         structure_at: file_name(&parts.structure_path),
         merged,
      })
   }

   /// Where a key of the merged manifest is.
   pub(super) fn place(&self, key: &str) -> &str {
      match STRUCTURE_KEYS.contains(&key) {
         true => &self.structure_at,
         false => &self.at,
      }
   }

   /// A list of entries.
   pub(super) fn list(&self, key: &str) -> &[Json] {
      self.merged.entries(key)
   }

   /// A section, when the manifest has it.
   pub(super) fn section(&self, key: &str) -> Option<&Json> {
      self.merged.get(key)
   }

   /// Checks the kinds and lengths of the lists.
   pub(super) fn check_lists(&self) -> Outcome<()> {
      for (key, most) in LISTS {
         let at = self.place(key);

         match self.section(key) {
            Some(Json::Array(entries)) if entries.len() > most => refuse!("{at}: at most {most} {key}"),
            None | Some(Json::Array(_)) => {}
            Some(_) => refuse!("{at}: {key} must be a list"),
         }
      }

      match NEEDED_LISTS.iter().find(|(key, _)| self.list(key).is_empty()) {
         Some((key, what)) => refuse!("{}: needs at least one {what}", self.place(key)),
         None => Ok(()),
      }
   }

   /// The names of the lists.
   pub(super) fn lookups(&self) -> Outcome<Lookups> {
      let names = |kind: &'static str, key: &str, first: i64| {
         let at = format!("{}: {key}", self.place(key));
         Names::new(kind, self.list(key), &at, first)
      };
      Ok(Lookups {
         types: names("type", "types", 0)?,
         categories: names("category", "categories", 0)?,
         statuses: names("status", "statuses", 1)?,
         weathers: names("weather", "weathers", 0)?,
         moves: names("move", "moves", 0)?,
         passives: names("passive", "passives", 0)?,
         items: names("item", "items", 1)?,
         traits: names("trait", "traits", 0)?,
         formats: names("format", "formats", 0)?,
         presenters: names("presenter", "presenters", 0)?,
         parties: names("party", "parties", 0)?,
         stages: Names::default(),
      })
   }
}

/// The arguments of the placeholders the game's scripts declare; nothing without scripts or placeholders.
pub(super) fn script_placeholders(
   scripts: Option<&Path>,
   page: &Rc<CodePage>,
   at: &str,
   files: &mut Vec<PathBuf>,
) -> Outcome<Option<Placeholders>> {
   let Some(path) = scripts else {
      return Ok(None);
   };
   let name = file_name(path);
   let about =
      |problem: StudioError| StudioError::new(format!("{at}: scripts {name}: {}", problem.message()));
   let manifest = load(path)
      .map_err(|problem| StudioError::new(format!("cannot read {}: {}", path.display(), problem.message())))
      .map_err(about)?;
   let found = match manifest.has("placeholders") {
      true => {
         let folder = path.parent().unwrap_or(Path::new(""));
         let roles = named_record_roles(&manifest, folder).map_err(about)?;
         Some(FieldPlaceholders::new(&manifest, page.clone(), roles).map_err(about)?)
      }
      false => None,
   };
   files.push(resolved(path));
   let Some(found) = found else {
      return Ok(None);
   };
   let mut clash: Vec<&str> = found.codes.keys().map(String::as_str).collect();
   clash.retain(|name| BATTLE_PLACEHOLDERS.contains(name));
   clash.sort_unstable();

   if !clash.is_empty() {
      let clash = clash.join(", ");
      refuse!("{at}: the field placeholder(s) {clash} of {name} are also battle placeholders; rename them");
   }

   Ok(Some(found.codes))
}
