//! The Objects tab: a map's people, spotters and pickups, with their routes and event pages.

mod object_form;
mod page_form;
mod route_box;
mod settings;

use std::rc::Rc;

use self::route_box::{APPLY, RouteBox};
use self::settings::Settings;
use super::object_tools::ObjectChoice;
use super::shown_map::{FOLLOW, ShownMap};
use crate::compilers::script_names::ScriptNames;
use crate::compilers::world::rules;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::map_contents::objects::{
   self, CUSTOM, DEFAULT_FREQUENCY, DEFAULT_SPEED, MAX_OBJECTS, MAX_VIEW_OBJECTS, OPTIONS, RouteChange,
   STATIC, VIEW_SIDES,
};
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::worlds::{Desk, Panel, buttons};
use crate::worlds::{World, script_names};

/// The object view a map gets when its box is ticked: cells left, right, up and down.
const DEFAULT_VIEW: [i64; 4] = [9, 10, 7, 9];

/// Width the forms start with, in pixels.
const FORM_WIDTH: i32 = 480;

/// The steps a page's own route starts with.
const NEW_ROUTE: [&str; 2] = ["turn random", "wait 60"];

/// Start the ids of the elements of a part.
const VIEW_PREFIX: &str = "view:";
const OBJECT_PREFIX: &str = "object:";
const ARGS_PREFIX: &str = "args:";
const OPTION_PREFIX: &str = "option:";
const ROUTE_PREFIX: &str = "route:";
const PAGE_PREFIX: &str = "page:";
const WHEN_PREFIX: &str = "when:";
const SELF_PREFIX: &str = "self:";
const PAGE_OPTION_PREFIX: &str = "page_option:";
const PAGE_ROUTE_PREFIX: &str = "page_route:";

const VIEW_NOTE: &str = "Objects spawn when the player comes this close (cells left, right, up, down) and go when both \
                         they and their start are outside";

/// Names the scripts manifest and the world offer.
#[derive(Default)]
struct Offered {
   scripts: Vec<String>,
   flags: Vec<String>,
   variables: Vec<String>,
   /// Whether the scripts manifest could be read: only then a route's flags are checked.
   are_known: bool,
   sprites: Vec<String>,
   vehicles: Vec<String>,
   kinds: Vec<String>,
}

/// The Objects tab.
pub struct ObjectsPanel {
   desk: Desk,
   map: ShownMap,
   chosen: Rc<ObjectChoice>,
   /// The cell in the form: a new object is put there.
   at: (i64, i64),
   page: Option<usize>,
   offered: Offered,
   route: RouteBox,
   page_route: RouteBox,
   problems: String,
   has_errors: bool,
   /// The map and the revisions the problems are of.
   seen: String,
}

impl ObjectsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         map: ShownMap::default(),
         chosen: game.shared(),
         at: (0, 0),
         page: None,
         offered: Offered::default(),
         route: RouteBox::default(),
         page_route: RouteBox::default(),
         problems: String::new(),
         has_errors: false,
         seen: String::new(),
      }
   }

   fn map_name(&self) -> String {
      self.map.name.clone().unwrap_or_default()
   }

   fn map_document(&self) -> Option<DocumentRef> {
      self.desk.world.map(self.map.name.as_deref()?).ok()
   }

   /// The object chosen: its local ID and a copy of it.
   fn object(&self) -> Option<(i64, Json)> {
      let document = self.map_document()?;
      let data = document.data();
      let (index, object) = self.chosen.on(&self.map_name(), &data)?;
      Some((index as i64, object.clone()))
   }

   /// The page chosen: its place and a copy of it.
   fn chosen_page(&self) -> Option<(i64, Json)> {
      let (_, object) = self.object()?;
      let place = self.page?;
      let page = object.entries("pages").get(place)?;
      page.as_object().is_some().then(|| (place as i64, page.clone()))
   }

   /// Changes the map as one step. Tells whether it went through.
   fn change<T>(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<T>) -> Option<T> {
      let document = self.map_document()?;
      self.desk.step(label, &document, || document.edit(label, change))
   }

   fn choose(&mut self, index: usize) {
      if let Some(document) = self.map_document() {
         self.chosen.choose(&self.map_name(), &document.data(), index);
      }
   }

   // -- the map's settings and objects --------------------------------------------------------------------------------

   /// The cells around the player that the map's objects appear in.
   fn view(&self) -> Option<Vec<i64>> {
      let document = self.map_document()?;
      let data = document.data();
      let view = data.given("object_view")?;
      let sides = view.as_array().map(Vec::as_slice).unwrap_or_default();
      let side = |place: usize| sides.get(place).and_then(Json::as_integer);
      Some(
         (0..VIEW_SIDES.len())
            .map(|place| side(place).unwrap_or_default())
            .collect(),
      )
   }

   fn change_view(&mut self, view: Option<Vec<i64>>) {
      let or_default = |view: Vec<i64>| match view.iter().all(|cells| *cells == 0) {
         true => DEFAULT_VIEW.to_vec(),
         false => view,
      };
      let view = view.map(or_default);

      if view != self.view() {
         self.change("Object view", |map| objects::set_view(map, view.as_deref()));
      }
   }

   fn add(&mut self) {
      if self.map.name.is_none() {
         self.desk.explain("Add object", "map");
         return;
      }

      let (x, y) = self.at;

      if let Some(index) = self.change("Add object", |map| objects::add(map, x, y, None, &[])) {
         self.choose(index);
      }
   }

   fn remove(&mut self) {
      let Some((index, _)) = self.object() else {
         self.desk.explain("Remove", "object");
         return;
      };

      if let Some(moved) = self.change("Remove object", |map| objects::remove(map, index)) {
         self.chosen.clear();

         if !moved.is_empty() {
            self.desk.say(format!(
               "Local IDs after {index} moved down by one ({}); scripts naming them by number must follow.",
               moved.join(", ")
            ));
         }
      }
   }

   // -- the chosen object ---------------------------------------------------------------------------------------------

   /// Changes fields of the chosen object.
   fn set(&mut self, fields: &[(&str, Option<Json>)]) {
      let Some((index, object)) = self.object() else {
         return;
      };
      let own = |field: &str| -> Option<Json> {
         let default: Json = match field {
            "sight" | "until" => {
               return object
                  .get("spotter")
                  .and_then(|spotter| spotter.get(field))
                  .cloned();
            }
            "elevation" => 0.into(),
            "facing" => "down".into(),
            "movement" => STATIC.into(),
            "speed" => DEFAULT_SPEED.into(),
            "frequency" => DEFAULT_FREQUENCY.into(),
            "trigger" => "action".into(),
            _ => return object.get(field).cloned(),
         };
         object.get(field).cloned().or(Some(default))
      };
      let is_empty = |value: &Option<Json>| {
         value
            .as_ref()
            .is_none_or(|value| value.is_null() || *value == 0.into())
      };
      let is_same = |(field, value): &(&str, Option<Json>)| {
         let own = own(field);
         own == *value || (value.is_none() && is_empty(&own))
      };

      if !fields.iter().all(is_same) {
         self.change("Change object", |map| objects::set(map, index, fields));
      }
   }

   fn shift(&mut self) {
      let Some((index, object)) = self.object() else {
         return;
      };
      let (x, y) = self.at;

      if object.get("at") != Some(&Json::array([x, y])) {
         self.change("Move object", |map| objects::shift(map, index, x, y));
      }
   }

   fn rename(&mut self, name: &str) {
      let Some((index, object)) = self.object() else {
         return;
      };

      if object.text("name") != Some(name)
         && self
            .change("Rename object", |map| objects::rename(map, index, name))
            .is_some()
      {
         self.choose(index as usize);
      }
   }

   /// Takes a field of the chosen object.
   fn field_input(&mut self, field: &str, input: &Input) {
      let Some((_, object)) = self.object() else {
         return;
      };
      let text = input.text().unwrap_or_default().trim();
      let number = input.number();
      let named = (!text.is_empty()).then(|| Json::from(text));

      match field {
         "name" => self.rename(text),
         "x" => {
            self.at.0 = number.unwrap_or(self.at.0);
            self.shift();
         }
         "y" => {
            self.at.1 = number.unwrap_or(self.at.1);
            self.shift();
         }
         "elevation" | "speed" | "frequency" => {
            if let Some(number) = number {
               self.set(&[(field, Some(number.into()))]);
            }
         }
         "sight" => self.set(&[(field, number.filter(|sight| *sight != 0).map(Json::from))]),
         "sprite" => {
            if named.is_some() {
               self.set(&[(field, named)]);
            }
         }
         "range_x" | "range_y" => {
            let movement = object.text("movement").unwrap_or(STATIC);

            if let Some(number) = number.filter(|_| objects::is_ranged(movement)) {
               let range = object_form::range_with(&object, field == "range_y", number);
               self.set(&[("range", Some(range))]);
            }
         }
         "self_switches" => self.set(&[(field, input.flag().then_some(true.into()))]),
         "facing" | "movement" | "trigger" | "script" | "flag" | "until" | "kind" => {
            self.set(&[(field, named)])
         }
         _ => {}
      }
   }

   fn settings_input(&mut self, id: &str, input: &Input) {
      let Some((_, object)) = self.object() else {
         return;
      };
      let mut settings = Settings::of(
         object.text("movement").unwrap_or(STATIC),
         object.get("movement_args"),
      );

      if settings.change(id, input) {
         self.set(&[("movement_args", settings.stored())]);
      }
   }

   fn option_input(&mut self, option: &str, is_on: bool) {
      let Some((index, object)) = self.object() else {
         return;
      };
      let Some((_, default)) = OPTIONS.into_iter().find(|(known, _)| *known == option) else {
         return;
      };

      if object_form::option_of(&object, option, default) != is_on {
         let value = (is_on != default).then_some(is_on);
         self.change("Change option", |map| {
            objects::set_option(map, index, None, option, value)
         });
      }
   }

   fn apply_route(&mut self, page: Option<i64>, route: &RouteChange) {
      if let Some((index, _)) = self.object() {
         self.change("Set route", |map| {
            objects::set_route(map, index, page, Some(route))
         });
      }
   }

   // -- what is shown -------------------------------------------------------------------------------------------------

   fn map_rows(&self) -> [Element; 2] {
      let top = Element::group(
         Kind::Row,
         "map_row",
         vec![self.map.chooser("map", &self.desk.world), self.map.follow_check()],
      );
      let view = self.view();
      let is_stacked = self
         .map_document()
         .is_some_and(|document| document.data().get("stacked_objects") == Some(&Json::Bool(true)));
      let tip = format!(
         "{VIEW_NOTE}; a map with a view may list up to {MAX_VIEW_OBJECTS} objects, one without at most {MAX_OBJECTS}"
      );
      let mut row = vec![Element::check("view", "Object view", view.is_some()).with_tip(tip)];

      for (place, side) in VIEW_SIDES.into_iter().enumerate() {
         let cells = view.as_ref().map_or(0, |view| view[place]);
         let id = format!("{VIEW_PREFIX}{side}");
         row.push(
            Element::number(id, side, cells, 0, crate::compilers::map_compiler::MAX_VIEW_CELLS)
               .with_tip(format!("cells {side} of the player"))
               .when(view.is_some()),
         );
      }

      row.push(
         Element::check("stacked", "Stacked objects", is_stacked)
            .with_tip("Objects may share a cell (data whose flags keep one of them there at a time)"),
      );
      [top, Element::group(Kind::Row, "view_row", row)]
   }

   fn object_list(&self) -> Element {
      let document = self.map_document();
      let data = document.as_ref().map(|document| document.data());
      let listed = data.as_ref().map(|map| objects::objects(map)).unwrap_or_default();
      let row = |(index, object): (usize, &Json)| {
         let at = object.entries("at");
         let part = |place: usize| at.get(place).map_or("?".to_string(), plain);
         let name = plain(object.get("name").unwrap_or(&Json::Null));
         Row::new(
            index.to_string(),
            [
               index.to_string(),
               name,
               format!("{},{}", part(0), part(1)),
               objects::describe(object),
            ],
         )
      };
      let known = listed
         .iter()
         .enumerate()
         .filter(|(_, object)| object.as_object().is_some());
      let rows = known.map(row).collect();
      let chosen = self.object().map(|(index, _)| index.to_string());
      let columns = ["ID", "Name", "Cell", "What"].map(|title| (title, Default::default()));
      Element::table("objects", chosen.unwrap_or_default(), columns, rows).growing()
   }

   /// Reads what takes long to find, once for every change of the world.
   fn look(&mut self) {
      let world = &self.desk.world;
      let key = format!("{:?}|{}", self.map.name, world.revisions());

      if self.seen == key {
         return;
      }

      self.seen = key;
      let names = script_names::of(world);
      let are_known = names.is_ok();
      let names = names.unwrap_or_else(|_| ScriptNames::default());
      let mut sprites: Vec<String> = objects::game_sprites(world)
         .unwrap_or_default()
         .into_iter()
         .collect();
      sprites.sort();
      let data = world.file().data();
      self.offered = Offered {
         scripts: names
            .scripts
            .as_ref()
            .map(script_names::in_order)
            .unwrap_or_default(),
         flags: script_names::in_order(&names.flags),
         variables: script_names::variables_in_order(&names),
         are_known,
         sprites,
         vehicles: rules::vehicle_names(&data),
         kinds: rules::object_kinds(&data).unwrap_or_default(),
      };
      let (problems, has_errors) = match objects::diagnostics(world, self.map.name.as_deref()) {
         Ok(found) => {
            let line = |finding: &crate::worlds::Diagnostic| {
               format!("{}: {}", finding.severity.text(), finding.message)
            };
            let mut lines: Vec<String> = found.iter().map(line).collect();
            let has_errors = found
               .iter()
               .any(|finding| finding.severity == crate::worlds::Severity::Error);
            let other = crate::map_contents::events::check(world)
               .err()
               .filter(|_| !has_errors);

            if let Some(problem) = &other {
               lines.insert(0, format!("error: {}", problem.message()));
            }

            (lines.join("\n"), has_errors || other.is_some())
         }
         Err(problem) => (format!("error: {}", problem.message()), true),
      };
      self.problems = problems;
      self.has_errors = has_errors;
   }

   /// The flags a route may name; nothing when they are not known.
   fn route_flags(&self) -> Option<&[String]> {
      self.offered.are_known.then_some(&self.offered.flags)
   }
}

impl Panel for ObjectsPanel {
   fn id(&self) -> &'static str {
      "objects"
   }

   fn title(&self) -> &'static str {
      "Objects"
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

   fn shown(&mut self) {
      self.map.follow(&self.desk.game);
      self.refresh();
   }

   fn refresh(&mut self) {
      self.map.refresh(&self.desk.world);
      self.look();
      let object = self.object();
      let page = self.chosen_page();

      if let Some((_, object)) = &object {
         let at = object.entries("at");
         let part = |place: usize| at.get(place).and_then(Json::as_integer).unwrap_or_default();
         self.at = (part(0), part(1));
      }

      let place = |part: Option<i64>| {
         format!(
            "{:?}|{:?}|{part:?}",
            self.map.name,
            object.as_ref().map(|(i, _)| *i)
         )
      };
      let route = object.as_ref().and_then(|(_, object)| object.get("route"));
      let page_route = page.as_ref().and_then(|(_, page)| page.get("route"));
      let (own, of_page) = (place(None), place(page.as_ref().map(|(place, _)| *place)));
      self.route.fill(&own, route);
      self.page_route.fill(&of_page, page_route);
   }

   fn form(&self) -> Element {
      let problems = match (self.has_errors, self.problems.is_empty()) {
         (true, _) => Element::problem("problems", &self.problems),
         (false, true) => Element::note("problems", "No object problems."),
         (false, false) => Element::note("problems", &self.problems),
      };
      let [top, view] = self.map_rows();
      let left = Element::group(
         Kind::Column,
         "objects_pane",
         vec![
            top,
            view,
            self.object_list(),
            buttons(
               "object_buttons",
               [
                  (
                     "add",
                     "Add object",
                     "A new object at the cell in the form (or use the Objects map tool to click one)",
                  ),
                  (
                     "remove",
                     "Remove",
                     "Remove the chosen object (the local IDs after it move down by one)",
                  ),
               ],
            ),
            problems,
         ],
      )
      .growing();
      let right = Element::group(
         Kind::Scroll,
         "object_forms",
         vec![self.object_form(), self.page_section()],
      )
      .wide(FORM_WIDTH);
      Element::group(Kind::Split, "objects_page", vec![left, right])
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default();

      match id {
         "map" => {
            if !text.is_empty() && self.map.name.as_deref() != Some(text) {
               self.map.choose(text, &self.desk.game);
               self.map.follows = false;
               self.chosen.clear();
            }
         }
         FOLLOW => {
            self.map.follow_changed(&input, &self.desk.game);
         }
         "view" => {
            let view = input
               .flag()
               .then(|| self.view().unwrap_or(vec![0; VIEW_SIDES.len()]));
            self.change_view(view);
         }
         "stacked" => {
            let is_allowed = input.flag();
            self.change("Stacked objects", |map| {
               objects::set_stacked(map, is_allowed);
               Ok(())
            });
         }
         "objects" => {
            if let Ok(index) = text.parse() {
               self.choose(index);
               self.page = None;
            }
         }
         "add" => self.add(),
         "remove" => self.remove(),
         "pages" => self.page = text.parse().ok(),
         "page_add" => self.add_page(),
         "page_remove" => self.remove_page(),
         "page_up" => self.move_page(-1),
         "page_down" => self.move_page(1),
         _ => self.part_input(id, &input),
      }
   }
}

impl ObjectsPanel {
   /// Takes the input of a part of the forms.
   fn part_input(&mut self, id: &str, input: &Input) {
      if let Some(side) = id.strip_prefix(VIEW_PREFIX) {
         let place = VIEW_SIDES.iter().position(|known| *known == side);

         if let (Some(place), Some(mut view), Some(cells)) = (place, self.view(), input.number()) {
            view[place] = cells;
            self.change_view(Some(view));
         }
      } else if let Some(field) = id.strip_prefix(OBJECT_PREFIX) {
         self.field_input(field, input);
      } else if let Some(setting) = id.strip_prefix(ARGS_PREFIX) {
         self.settings_input(setting, input);
      } else if let Some(option) = id.strip_prefix(OPTION_PREFIX) {
         self.option_input(option, input.flag());
      } else if let Some(part) = id.strip_prefix(ROUTE_PREFIX) {
         self.route.change(part, input);

         if part == APPLY {
            self.apply_route(None, &self.route.route());
         }
      } else if let Some(part) = id.strip_prefix(PAGE_ROUTE_PREFIX) {
         self.page_route.change(part, input);

         if let Some((page, _)) = self.chosen_page().filter(|_| part == APPLY) {
            self.apply_route(Some(page), &self.page_route.route());
         }
      } else if let Some(field) = id.strip_prefix(PAGE_PREFIX) {
         self.page_input(field, input);
      } else if let Some(condition) = id.strip_prefix(WHEN_PREFIX) {
         self.condition_input(condition, input);
      } else if let Some(letter) = id.strip_prefix(SELF_PREFIX) {
         self.letter_input(letter, input.flag());
      } else if let Some(option) = id.strip_prefix(PAGE_OPTION_PREFIX) {
         self.page_option_input(option, input.flag());
      }
   }
}
