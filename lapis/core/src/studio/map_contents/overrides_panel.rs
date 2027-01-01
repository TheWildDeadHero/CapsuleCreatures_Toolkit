//! The Override sets tab: a map's named sets of cells that scripts apply and clear, with how long each lasts, what the
//! map tool paints, and a picture of the set.

use std::rc::Rc;

use super::override_tools::{OverrideChoice, PaintChoice};
use super::picture_view::PictureView;
use super::shown_map::{FOLLOW, ShownMap};
use crate::compilers::map_compiler::OVERRIDE_VALUES;
use crate::compilers::script_names::ScriptNames;
use crate::documents::DocumentRef;
use crate::json::{Json, plain};
use crate::map_contents::override_sets::{
   self, BY_FLAG, BY_VARIABLE, FIRST_VALUE, LASTING, Lasting, Look, UNTIL_LEFT, place_of,
};
use crate::studio::GameRef;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, KEY_MARK, Kind, Row};
use crate::studio::page::Answer;
use crate::studio::worlds::{Desk, Panel, buttons, choice_of};
use crate::worlds::format::CHUNK;
use crate::worlds::{World, map_dictionary, script_names};

/// Texts of [`LASTING`].
const LASTING_TEXTS: [&str; 3] = ["until the map is left", "through a flag", "through a variable"];

/// The metatile chooser's entry for a layer that shows nothing.
const NOTHING: &str = "(nothing)";

/// Screen pixels per pixel of the picture, and the cells around the set.
const PREVIEW_ZOOM: f64 = 3.0;
const PREVIEW_MARGIN: i64 = 1;

/// Widths the outer parts start with, in pixels.
const LIST_WIDTH: i32 = 280;
const PREVIEW_WIDTH: i32 = 420;

/// Ids of the questions.
const ADD: &str = "add_set";
const RENAME: &str = "rename_set";

/// The Override sets tab.
pub struct OverridesPanel {
   desk: Desk,
   map: ShownMap,
   tool: Rc<OverrideChoice>,
   chosen: Option<String>,
   /// How the set is to last when the flag or variable for it is not chosen yet.
   wanted: Option<&'static str>,
   layer: i64,
   metatile: String,
   /// The metatiles of the map's dictionary.
   metatiles: Vec<String>,
   /// The cells chosen in the table, by their places.
   cells: Vec<usize>,
   is_applied: bool,
   preview: PictureView,
   problems: String,
   names: ScriptNames,
   /// What the picture and the problems are of.
   seen: String,
}

impl OverridesPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         map: ShownMap::default(),
         tool: game.shared(),
         chosen: None,
         wanted: None,
         layer: 0,
         metatile: NOTHING.to_string(),
         metatiles: Vec::new(),
         cells: Vec::new(),
         is_applied: true,
         preview: PictureView::new(PREVIEW_ZOOM),
         problems: String::new(),
         names: ScriptNames::default(),
         seen: String::new(),
      }
   }

   fn map_name(&self) -> String {
      self.map.name.clone().unwrap_or_default()
   }

   fn map_document(&self) -> Option<DocumentRef> {
      self.desk.world.map(self.map.name.as_deref()?).ok()
   }

   /// A copy of the set chosen.
   fn set(&self) -> Option<Json> {
      let document = self.map_document()?;
      let data = document.data();
      override_sets::find(&data, self.chosen.as_deref()?).ok().cloned()
   }

   /// The metatile that is painted; nothing: the layer shows none.
   fn painted(&self) -> Option<String> {
      let is_metatile = !self.metatile.is_empty() && self.metatile != NOTHING;
      is_metatile.then(|| self.metatile.clone())
   }

   /// Shows another set, or none.
   fn choose(&mut self, name: Option<String>) {
      self.chosen = name;
      self.wanted = None;
      self.cells.clear();
   }

   /// The first cell of the map's first chunk: a new set starts there.
   fn first_cell(&self) -> (i64, i64) {
      let first = self.map_document().and_then(|document| {
         let data = document.data();
         let chunk = data.entries("chunks").first()?;
         let [x, y] = chunk.entries("at") else {
            return None;
         };
         Some((x.as_integer()?, y.as_integer()?))
      });
      let (x, y) = first.unwrap_or_default();
      (x * CHUNK as i64, y * CHUNK as i64)
   }

   fn add(&mut self, name: &str) {
      let (Some(document), map) = (self.map_document(), self.map_name()) else {
         return;
      };
      let (world, cell, metatile) = (Rc::clone(&self.desk.world), self.first_cell(), self.painted());
      let layer = self.layer;
      let added = self.desk.step("Add override set", &document, || {
         override_sets::add(&world, &map, name, cell, layer, metatile.as_deref())
      });

      if added.is_some() {
         self.choose(Some(name.to_string()));
      }
   }

   fn rename(&mut self, new: &str) {
      let (Some(document), Some(old)) = (self.map_document(), self.chosen.clone()) else {
         return;
      };
      let (world, map) = (Rc::clone(&self.desk.world), self.map_name());
      let renamed = self.desk.step("Rename override set", &document, || {
         override_sets::rename(&world, &map, &old, new, true)
      });

      if let Some(files) = renamed {
         let written = match files.len() {
            0 => String::new(),
            count => format!("; {count} script file(s) rewritten"),
         };
         self.desk.say(format!("Override set {old} is {new}{written}"));
         self.chosen = Some(new.to_string());
      }
   }

   fn remove(&mut self) {
      let (Some(document), Some(name)) = (self.map_document(), self.chosen.clone()) else {
         self.desk.explain("Remove override set", "override set");
         return;
      };
      let (world, map) = (Rc::clone(&self.desk.world), self.map_name());
      let removed = self.desk.step("Remove override set", &document, || {
         override_sets::remove(&world, &map, &name, false)
      });

      if removed.is_some() {
         self.choose(None);
      }
   }

   /// How the set lasts, or is to last once a flag or variable is chosen.
   fn lasting(&self) -> Lasting {
      let stored = self.set().map_or(
         Lasting {
            kind: UNTIL_LEFT,
            name: None,
            value: None,
         },
         |set| override_sets::lasting(&set),
      );

      match self.wanted {
         Some(kind) => Lasting {
            kind,
            name: None,
            value: None,
         },
         None => stored,
      }
   }

   fn change_lasting(&mut self, kind: &'static str, which: Option<String>, value: Option<i64>) {
      if kind != UNTIL_LEFT && which.is_none() {
         self.wanted = Some(kind);
         return;
      }

      self.wanted = None;
      let (Some(document), Some(name), Some(set)) = (self.map_document(), self.chosen.clone(), self.set())
      else {
         return;
      };
      let new = Lasting {
         kind,
         name: which.as_deref().filter(|_| kind != UNTIL_LEFT).map(Json::from),
         value: value.filter(|_| kind == BY_VARIABLE).map(Json::from),
      };

      if override_sets::lasting(&set) != new {
         const LABEL: &str = "Override set persistence";
         self.desk.step(LABEL, &document, || {
            document.edit(LABEL, |map| {
               override_sets::set_lasting(map, &name, kind, which.as_deref(), value)
            })
         });
      }
   }

   /// Takes a change of how the set lasts.
   fn lasting_input(&mut self, id: &str, input: &Input) {
      let now = self.lasting();
      let text = input.text().unwrap_or_default().trim();
      let named = now.name.as_ref().map(plain);
      let value = now
         .value
         .as_ref()
         .and_then(Json::as_integer)
         .unwrap_or(FIRST_VALUE);

      match id {
         "lasts" => {
            let kind = LASTING.into_iter().find(|kind| *kind == text);

            if let Some(kind) = kind.filter(|kind| *kind != now.kind) {
               self.change_lasting(kind, None, None);
            }
         }
         "which" => {
            let which = (!text.is_empty()).then(|| text.to_string());
            self.change_lasting(now.kind, which, Some(value));
         }
         _ => {
            if let (Some(value), true) = (input.number(), named.is_some()) {
               self.change_lasting(now.kind, named, Some(value));
            }
         }
      }
   }

   /// Where the cells chosen in the table are.
   fn chosen_cells(&self) -> Vec<override_sets::Place> {
      let Some(set) = self.set() else {
         return Vec::new();
      };
      let cells = set.entries("cells");
      let chosen = self.cells.iter().filter_map(|place| cells.get(*place));
      chosen.filter_map(place_of).collect()
   }

   /// Takes the chosen cells out of the set, or lets them show what is painted.
   fn change_cells(&mut self, label: &str, missing: &str, is_repaint: bool) {
      let chosen = self.chosen_cells();
      let (Some(document), Some(name)) = (
         self.map_document(),
         self.chosen.clone().filter(|_| !chosen.is_empty()),
      ) else {
         self.desk.explain(missing, "cell");
         return;
      };
      let (layer, metatile) = (self.layer, self.painted());
      self.desk.step(label, &document, || {
         document.edit(label, |map| {
            for cell in chosen {
               let at = [(cell.x, cell.y)];

               if is_repaint {
                  let look = Look::Metatile(metatile.as_deref());
                  override_sets::paint(map, &name, &at, layer, look)?;
               }

               if !is_repaint || cell.layer != layer {
                  override_sets::erase(map, &name, &at, cell.layer)?;
               }
            }

            Ok(())
         })
      });
      self.cells.clear();
   }

   // -- what is shown -------------------------------------------------------------------------------------------------

   /// Draws the set and looks for what is wrong, once for every change of the world or of what is chosen.
   fn look(&mut self) {
      let world = &self.desk.world;
      let key = format!(
         "{:?}|{:?}|{}|{}",
         self.map.name,
         self.chosen,
         self.is_applied,
         world.revisions()
      );

      if self.seen == key {
         return;
      }

      self.seen = key;
      self.names = script_names::of(world).unwrap_or_default();
      let map = self.map_name();
      let names = |document: DocumentRef| {
         map_dictionary::names(&document.data(), &|tileset| world.metatile_names(tileset))
      };
      self.metatiles = world.map(&map).map(names).unwrap_or_default();

      if !self.metatiles.contains(&self.metatile) {
         self.metatile = NOTHING.to_string();
      }

      let picture = self
         .chosen
         .as_deref()
         .and_then(|name| override_sets::picture(world, &map, name, self.is_applied, PREVIEW_MARGIN).ok());
      self.preview.show(picture);
      self.problems = match override_sets::diagnostics(world, Some(&map)) {
         _ if self.chosen.is_none() => String::new(),
         Ok(found) => {
            let messages: Vec<String> = found.into_iter().map(|finding| finding.message).collect();
            messages.join("\n")
         }
         Err(problem) => problem.message().to_string(),
      };
   }

   fn set_list(&self) -> Element {
      let document = self.map_document();
      let data = document.as_ref().map(|document| document.data());
      let sets = data
         .as_ref()
         .map(|map| override_sets::sets(map))
         .unwrap_or_default();
      let row = |set: &Json| {
         let lasting = override_sets::lasting(set);
         let which = lasting.name.as_ref().map(plain).unwrap_or_default();
         let value = lasting
            .value
            .map(|value| format!("={}", plain(&value)))
            .unwrap_or_default();
         let lasts = match lasting.kind {
            UNTIL_LEFT => String::new(),
            _ => format!(" ({which}{value})"),
         };
         let name = plain(set.get("name").unwrap_or(&Json::Null));
         let count = set.entries("cells").len();
         Row::new(name.clone(), [format!("{name}: {count} cell(s){lasts}")])
      };
      let known = sets.iter().filter(|set| set.as_object().is_some());
      Element::rows(
         "sets",
         self.chosen.clone().unwrap_or_default(),
         known.map(row).collect(),
      )
      .growing()
   }

   fn lasting_fields(&self, has_set: bool) -> [Element; 3] {
      let lasting = self.lasting();
      let offered = match lasting.kind {
         BY_FLAG => script_names::in_order(&self.names.flags),
         _ => script_names::variables_in_order(&self.names),
      };
      let which = lasting.name.as_ref().map(plain).unwrap_or_default();
      let value = lasting
         .value
         .as_ref()
         .and_then(Json::as_integer)
         .unwrap_or(FIRST_VALUE);
      let kinds = LASTING.into_iter().zip(LASTING_TEXTS);
      let (lowest, highest) = OVERRIDE_VALUES;
      [
         Element::choice("lasts", "Lasts", lasting.kind, kinds).when(has_set),
         Element::line("which", "Flag / variable", which)
            .suggesting(offered)
            .when(has_set && lasting.kind != UNTIL_LEFT),
         Element::number("value", "Value", value, lowest, highest)
            .when(has_set && lasting.kind == BY_VARIABLE && lasting.name.is_some()),
      ]
   }

   fn paint_fields(&self) -> [Element; 2] {
      let document = self.map_document();
      let data = document.as_ref().map(|document| document.data());
      let layers = data.as_ref().map_or(0, |map| map.entries("layers").len());
      let options = [NOTHING.to_string()]
         .into_iter()
         .chain(self.metatiles.iter().cloned());
      let highest = layers.saturating_sub(1) as i64;
      [
         Element::number("layer", "Paint on layer", self.layer, 0, highest),
         choice_of("metatile", "Paint metatile", &self.metatile, options),
      ]
   }

   fn cell_table(&self, set: Option<&Json>) -> Element {
      let cells = set.map(|set| set.entries("cells")).unwrap_or_default();
      let row = |(place, cell): (usize, &Json)| {
         let at = cell.entries("cell");
         let part = |place: usize| at.get(place).map_or("?".to_string(), plain);
         let look = match cell.get("entries") {
            Some(entries) => format!("entries {}", plain(entries)),
            None => cell.given("metatile").map_or(NOTHING.to_string(), plain),
         };
         let layer = cell.get("layer").map_or("0".to_string(), plain);
         Row::new(
            place.to_string(),
            [format!("{},{}", part(0), part(1)), layer, look],
         )
      };
      let rows = cells.iter().enumerate().map(row).collect();
      let chosen: Vec<String> = self.cells.iter().map(|place| place.to_string()).collect();
      let columns = ["Cell", "Layer", "Shows"].map(|title| (title, Default::default()));
      Element {
         many: true,
         ..Element::table("cells", chosen.join(&KEY_MARK.to_string()), columns, rows)
      }
      .growing()
   }

   fn set_form(&self) -> Element {
      let set = self.set();
      let mut parts: Vec<Element> = self.lasting_fields(set.is_some()).to_vec();
      parts.extend(self.paint_fields());
      parts.push(self.cell_table(set.as_ref()));
      parts.push(buttons(
         "cell_buttons",
         [
            ("take_out", "Take out", "Take the chosen cells out of the set"),
            (
               "repaint",
               "Repaint",
               "The chosen cells show the paint metatile on the paint layer",
            ),
         ],
      ));
      Element::group(Kind::Column, "set_form", parts).growing()
   }
}

impl Panel for OverridesPanel {
   fn id(&self) -> &'static str {
      "overrides"
   }

   fn title(&self) -> &'static str {
      "Override sets"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      self.map_document()
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == "preview").then_some(&mut self.preview as &mut dyn Canvas)
   }

   fn shown(&mut self) {
      if self.map.follow(&self.desk.game) {
         self.choose(None);
      }

      self.refresh();
   }

   fn refresh(&mut self) {
      self.map.refresh(&self.desk.world);
      let (names, layers) = self.map_document().map_or((Vec::new(), 0), |document| {
         let data = document.data();
         (override_sets::names(&data), data.entries("layers").len())
      });

      if !self.chosen.as_ref().is_some_and(|name| names.contains(name)) {
         self.choose(names.first().cloned());
      }

      self.layer = self.layer.clamp(0, layers.saturating_sub(1) as i64);
      let count = self.set().map_or(0, |set| set.entries("cells").len());
      self.cells.retain(|place| *place < count);
      self.look();
      self.tool.choose(PaintChoice {
         map: self.map_name(),
         set: self.chosen.clone(),
         layer: self.layer,
         metatile: self.painted(),
      });
   }

   fn form(&self) -> Element {
      let top = Element::group(
         Kind::Row,
         "map_row",
         vec![self.map.chooser("map", &self.desk.world), self.map.follow_check()],
      );
      let sets = Element::group(
         Kind::Column,
         "sets_pane",
         vec![
            Element::text(
               "sets_title",
               "Sets (scripts: override apply NAME; / override clear NAME;)",
            ),
            self.set_list(),
            buttons(
               "set_buttons",
               [
                  (
                     ADD,
                     "Add...",
                     "A new set, with the map's first painted cell (paint its cells with the Override sets map tool)",
                  ),
                  (
                     RENAME,
                     "Rename...",
                     "Scripts naming it follow (saved at once)",
                  ),
                  ("remove", "Remove", "Refused while scripts name it"),
               ],
            ),
         ],
      )
      .wide(LIST_WIDTH);
      let preview = Element::group(
         Kind::Column,
         "preview_pane",
         vec![
            Element::check("applied", "Applied (as after `override apply`)", self.is_applied),
            Element::new(Kind::Canvas, "preview", "Preview").growing(),
            Element::problem("problems", &self.problems),
         ],
      )
      .wide(PREVIEW_WIDTH);
      let body = Element::group(
         Kind::Split,
         "overrides_body",
         vec![sets, self.set_form(), preview],
      );
      Element::group(Kind::Column, "overrides_page", vec![top, body.growing()])
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default();

      match id {
         "map" => {
            if !text.is_empty() && self.map.name.as_deref() != Some(text) {
               self.map.choose(text, &self.desk.game);
               self.map.follows = false;
               self.choose(None);
            }
         }
         FOLLOW => {
            if self.map.follow_changed(&input, &self.desk.game) {
               self.choose(None);
            }
         }
         "sets" => self.choose((!text.is_empty()).then(|| text.to_string())),
         ADD if self.map.name.is_none() => self.desk.explain("Add override set", "map"),
         ADD => self
            .desk
            .ask_name(ADD, "Add override set", "Name (unique in the world):", ""),
         RENAME => match self.chosen.clone() {
            Some(name) => self
               .desk
               .ask_name(RENAME, "Rename override set", "New name:", &name),
            None => self.desk.explain("Rename override set", "override set"),
         },
         "remove" => self.remove(),
         "lasts" | "which" | "value" => self.lasting_input(id, &input),
         "layer" => self.layer = input.number().unwrap_or(self.layer),
         "metatile" => self.metatile = text.to_string(),
         "cells" => self.cells = input.keys().iter().filter_map(|key| key.parse().ok()).collect(),
         "take_out" => self.change_cells("Erase override cells", "Take out", false),
         "repaint" => self.change_cells("Paint override cells", "Repaint", true),
         "applied" => self.is_applied = input.flag(),
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(name) = answer.name("name").map(str::to_string) else {
         return;
      };

      match id {
         ADD => self.add(&name),
         RENAME => self.rename(&name),
         _ => {}
      }
   }
}
