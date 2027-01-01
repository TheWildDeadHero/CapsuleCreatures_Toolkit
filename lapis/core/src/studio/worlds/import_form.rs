//! The form of an import: the maps and tilesets of another world to tick, and what ticking them brings along.

use std::path::{Path, PathBuf};

use super::desk::{name_checks, names_after};
use crate::error::Outcome;
use crate::studio::form::{Element, Input, Kind};
use crate::worlds::World;
use crate::worlds::importer::{self, ImportPlan};

const NOTE: &str = "Tick what to import. A map brings the tilesets it draws from, their sheet images and the \
                    behaviors its cells use.";

/// Parts of notes that the form says in its own words.
const TOLD_NOTES: [&str; 2] = ["reused", "imported as"];

/// What the user did with the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportDeed {
   /// Ticked something, or nothing that counts.
   Changed,
   /// Agreed.
   Import,
   /// Gave up.
   Cancel,
}

/// The form's state.
pub struct ImportForm {
   title: String,
   /// What stands above everything else.
   intro: String,
   /// The world file the maps come from.
   pub path: PathBuf,
   source: World,
   /// The world as it is before the import.
   target: World,
   /// The maps ticked.
   pub maps: Vec<String>,
   /// The tilesets ticked.
   pub tilesets: Vec<String>,
   plan: Option<Outcome<ImportPlan>>,
}

impl ImportForm {
   /// A form that imports from a world file into another world.
   pub fn new(path: &Path, source: World, target: World) -> Self {
      let folder = source.file().folder().file_name().unwrap_or_default();
      Self {
         title: format!("Import from {}", folder.to_string_lossy()),
         intro: String::new(),
         path: path.to_path_buf(),
         source,
         target,
         maps: Vec::new(),
         tilesets: Vec::new(),
         plan: None,
      }
   }

   /// The form with a title and an introduction of its own, and every map ticked.
   pub fn with_all_maps(mut self, title: String, intro: String) -> Self {
      self.title = title;
      self.intro = intro;
      self.maps = self.source.map_names();
      self.plan_again();
      self
   }

   fn plan_again(&mut self) {
      let has_choice = !self.maps.is_empty() || !self.tilesets.is_empty();
      self.plan = has_choice.then(|| importer::plan(&self.target, &self.source, &self.maps, &self.tilesets));
   }

   /// What it shows.
   pub fn form(&self) -> Element {
      let list = |id: &str, title: &str, names: &[String], ticked: &[String]| {
         let checks = name_checks(id, names, ticked, true).growing();
         let heading = Element::heading(format!("{id}_heading"), title);
         Element::group(Kind::Column, format!("{id}_pane"), vec![heading, checks]).growing()
      };
      let (preview, can_import) = match &self.plan {
         None => (Element::text("preview", "Nothing ticked yet."), false),
         Some(Ok(plan)) => (Element::text("preview", described(plan)), true),
         Some(Err(refused)) => {
            let text = format!("Can't import: {}", refused.message());
            (Element::problem("preview", text), false)
         }
      };
      let mut parts = vec![Element::heading("import_heading", &self.title)];

      if !self.intro.is_empty() {
         parts.push(Element::text("import_intro", &self.intro));
      }

      parts.extend([
         Element::text("import_note", NOTE),
         Element::group(
            Kind::Split,
            "import_lists",
            vec![
               list("import_maps", "Maps", &self.source.map_names(), &self.maps),
               list(
                  "import_tilesets",
                  "Tilesets",
                  &self.source.tileset_names(),
                  &self.tilesets,
               ),
            ],
         )
         .growing(),
         preview,
         Element::group(
            Kind::Row,
            "import_buttons",
            vec![
               Element::button("import_accept", "Import", "").when(can_import),
               Element::button("import_cancel", "Cancel", ""),
            ],
         ),
      ]);
      Element::group(Kind::Column, "import_page", parts)
   }

   /// Takes what the user did.
   pub fn input(&mut self, id: &str, input: &Input) -> ImportDeed {
      match id {
         "import_accept" => return ImportDeed::Import,
         "import_cancel" => return ImportDeed::Cancel,
         "import_maps" => {
            if let Some(maps) = names_after(&self.source.map_names(), &self.maps, input) {
               self.maps = maps;
               self.plan_again();
            }
         }
         "import_tilesets" => {
            if let Some(tilesets) = names_after(&self.source.tileset_names(), &self.tilesets, input) {
               self.tilesets = tilesets;
               self.plan_again();
            }
         }
         _ => {}
      }

      ImportDeed::Changed
   }
}

/// A plan as the form describes it.
fn described(plan: &ImportPlan) -> String {
   let renamed = |name: &str, new: &str| {
      if name == new {
         String::new()
      } else {
         format!(" as {new}")
      }
   };
   let mut lines: Vec<String> = Vec::new();
   lines.extend(plan.tilesets.iter().map(|(name, place)| {
      if place.is_reused {
         format!("tileset {name}: already here, reused")
      } else {
         format!("tileset {name}: imported{}", renamed(name, &place.name))
      }
   }));
   lines.extend(
      plan
         .maps
         .iter()
         .map(|(name, new)| format!("map {name}: imported{}", renamed(name, new))),
   );
   let mut added = |what: &str, names: &[String]| {
      if !names.is_empty() {
         lines.push(format!("{what} added: {}", names.join(", ")));
      }
   };
   added("behaviors", &plan.behaviors);
   added("vehicle classes", &plan.modes);

   for (list, names) in &plan.names {
      added(&list.key().replace('_', " "), names);
   }

   let is_told = |note: &&String| !TOLD_NOTES.iter().any(|part| note.contains(part));
   lines.extend(plan.notes.iter().filter(is_told).cloned());
   lines.join("\n")
}
