//! The Locations tab: the transition of the world's warps, its banner styles, its locations with their banners and
//! previews, and the location of the shown map.

use std::rc::Rc;

use super::shown_map::{FOLLOW, ShownMap};
use crate::compilers::event_compiler::TRANSITIONS;
use crate::compilers::location_compiler::{
   DEFAULT_FRAMES, DEFAULT_SLIDE, MAX_BANNER_FRAMES, MAX_BANNER_SLIDE, MAX_NAME, STYLE_COLORS,
};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::map_contents::locations::{self, PREVIEW_RULES};
use crate::python_text::stripped;
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::maps::MapContext;
use crate::studio::page::{Answer, Ask};
use crate::studio::worlds::{Desk, Panel, buttons, choice_of};
use crate::worlds::{Cell, World};

/// The preview chooser's entry for a location without one.
const NO_PREVIEW: &str = "no preview";

/// Width the left part starts with, in pixels.
const STYLES_WIDTH: i32 = 420;

/// Ids of the questions.
const ADD_STYLE: &str = "add_style";
const CHOOSE_FRAME: &str = "choose_frame";
const ADD_LOCATION: &str = "add_location";
const ADD_SEQUENCE: &str = "add_sequence";

/// Start the ids of the fields of the chosen entries.
const STYLE_PREFIX: &str = "style:";
const LOCATION_PREFIX: &str = "location:";

/// The Locations tab.
pub struct LocationsPanel {
   desk: Desk,
   map: ShownMap,
   style: Option<String>,
   location: Option<String>,
   sequence: Option<usize>,
   problems: String,
   /// The revisions the problems are of.
   seen: String,
}

impl LocationsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         map: ShownMap::default(),
         style: None,
         location: None,
         sequence: None,
         problems: String::new(),
         seen: String::new(),
      }
   }

   /// A copy of the chosen style; nothing when it is broken.
   fn chosen_style(&self) -> Option<Json> {
      let world = self.desk.world.file().data();
      let style = locations::style(&world, self.style.as_deref()?)?;
      style.as_object().is_some().then(|| style.clone())
   }

   /// A copy of the chosen location; nothing when it is broken.
   fn chosen_location(&self) -> Option<Json> {
      let world = self.desk.world.file().data();
      locations::location(&world, self.location.as_deref()?)
         .ok()
         .cloned()
   }

   /// A copy of the chosen preview entry.
   fn chosen_sequence(&self) -> Option<Json> {
      let world = self.desk.world.file().data();
      let entries = locations::sequences(&world, self.location.as_deref()?);
      let entry = entries.get(self.sequence?)?;
      entry.as_object().is_some().then(|| entry.clone())
   }

   /// Runs a change that is a step of the world itself.
   fn step(&mut self, label: &str, change: impl FnOnce(&World) -> Outcome<()>) -> bool {
      let world = Rc::clone(&self.desk.world);
      let file = world.file().clone();
      self.desk.step(label, &file, || change(&world)).is_some()
   }

   // -- banner styles -------------------------------------------------------------------------------------------------

   fn set_style(&mut self, field: &str, value: Option<Json>) {
      let (Some(name), Some(style)) = (self.style.clone(), self.chosen_style()) else {
         return;
      };
      let default = default_of(field);

      // A field without a value is as its default.
      if style.get(field).cloned().or(default.clone()) != value.clone().or(default) {
         self.step("Change banner style", |world| {
            locations::set_style(world, &name, &[(field, value)])
         });
      }
   }

   fn style_input(&mut self, field: &str, input: &Input) {
      let text = stripped(input.text().unwrap_or_default());

      match field {
         "name" => {
            let Some(old) = self.style.clone().filter(|old| !text.is_empty() && old != text) else {
               return;
            };
            let renamed = self.desk.edit("Rename banner style", |world| {
               locations::rename_style(world, &old, text)
            });

            if renamed.is_some() {
               self.style = Some(text.to_string());
            }
         }
         "frames" | "slide" => {
            if let Some(number) = input.number() {
               self.set_style(field, Some(number.into()));
            }
         }
         _ => self.set_style(field, (!text.is_empty()).then(|| text.into())),
      }
   }

   fn remove_style(&mut self) {
      match self.style.clone() {
         Some(name) => {
            self.desk.edit("Remove banner style", |world| {
               locations::remove_style(world, &name)
            });
         }
         None => self.desk.explain("Remove banner style", "banner style"),
      }
   }

   // -- locations -----------------------------------------------------------------------------------------------------

   fn choose_location(&mut self, key: Option<String>) {
      self.location = key;
      self.sequence = None;
   }

   fn add_location(&mut self, key: &str, name: &str) {
      let banner = {
         let world = self.desk.world.file().data();
         locations::styles(&world).next().map(|(name, _)| name.clone())
      };
      let added = self.desk.edit("Add location", |world| {
         locations::add(world, key, name, banner.as_deref())
      });

      if added.is_some() {
         self.choose_location(Some(key.to_string()));
      }
   }

   fn remove_location(&mut self) {
      const LABEL: &str = "Remove location";
      let Some(key) = self.location.clone() else {
         self.desk.explain(LABEL, "location");
         return;
      };
      let world = Rc::clone(&self.desk.world);
      self.desk.attempt(LABEL, || locations::remove(&world, &key));
   }

   fn rename_location(&mut self, new: &str) {
      let Some(old) = self.location.clone() else {
         return;
      };

      if new.is_empty() || new == old {
         return;
      }

      let world = Rc::clone(&self.desk.world);
      let renamed = self
         .desk
         .attempt("Rename location", || locations::rename(&world, &old, new));

      if renamed.is_some() {
         self.location = Some(new.to_string());
      }
   }

   fn location_input(&mut self, field: &str, input: &Input) {
      let (Some(key), Some(location)) = (self.location.clone(), self.chosen_location()) else {
         return;
      };
      let text = input.text().unwrap_or_default();
      let typed: String = text.chars().take(MAX_NAME).collect();

      match field {
         "key" => self.rename_location(stripped(text)),
         "name" if location.text("name") != Some(&typed) => {
            self.desk.edit("Change location", |world| {
               locations::set(world, &key, Some(&typed), None)
            });
         }
         "banner" => {
            let banner = Some(text).filter(|banner| !banner.is_empty());

            if location.text("banner") != banner {
               self.desk.edit("Change location", |world| {
                  locations::set(world, &key, None, Some(banner))
               });
            }
         }
         "preview" => {
            let shows = Some(text).filter(|shows| *shows != NO_PREVIEW);
            self.desk.edit("Change preview", |world| {
               locations::set_preview(world, &key, shows)
            });
         }
         "sequence" | "when" => self.sequence_input(&key, field, stripped(text)),
         _ => {}
      }
   }

   fn sequence_input(&mut self, key: &str, field: &str, text: &str) {
      let (Some(entry), Some(index)) = (self.chosen_sequence(), self.sequence) else {
         return;
      };
      let when: Vec<String> = text
         .split(',')
         .map(stripped)
         .filter(|name| !name.is_empty())
         .map(str::to_string)
         .collect();
      let is_sequence = field == "sequence";
      let is_same = match is_sequence {
         true => text.is_empty() || entry.text("sequence") == Some(text),
         false => locations::conditions_of(&entry) == when,
      };

      if !is_same {
         self.step("Change preview sequence", |world| {
            let sequence = is_sequence.then_some(text);
            let when = (!is_sequence).then_some(when.as_slice());
            locations::set_sequence(world, key, index as i64, sequence, when)
         });
      }
   }

   fn remove_sequence(&mut self) {
      const LABEL: &str = "Remove preview sequence";

      match (self.location.clone(), self.sequence, self.chosen_sequence()) {
         (Some(key), Some(index), Some(_)) => {
            self.desk.edit(LABEL, |world| {
               locations::remove_sequence(world, &key, index as i64)
            });
         }
         _ => self.desk.explain(LABEL, "preview sequence"),
      }
   }

   /// Puts the shown map into a location, or into none.
   fn set_of_map(&mut self, key: Option<&str>) {
      let Some(name) = self.map.name.clone() else {
         return;
      };
      let Ok(document) = self.desk.world.map(&name) else {
         return;
      };

      if locations::of_map(&document.data()) != key {
         let world = Rc::clone(&self.desk.world);
         self.desk.step("Set location", &document, || {
            locations::set_of_map(&world, &name, key)
         });
      }
   }

   // -- what is shown -------------------------------------------------------------------------------------------------

   fn style_pane(&self) -> Element {
      let world = self.desk.world.file().data();
      let row = |(name, style): (&String, &Json)| {
         Row::new(
            name.clone(),
            [format!("{name}: {}", locations::describe_style(style))],
         )
      };
      let rows = locations::styles(&world).map(row).collect();
      let chosen = self.chosen_style();
      let has_style = chosen.is_some();
      let style = chosen.unwrap_or(Json::object([]));
      let text = |key: &str| style.get(key).map(plain).unwrap_or_default();
      let number = |key: &str, default: i64| match style.get(key) {
         Some(own) => own.as_integer().unwrap_or(1),
         None => default,
      };
      let frame = vec![
         Element::line("frame", "Frame", text("frame"))
            .with_hint("none: a plain box in the colors")
            .with_tip(
               "A 24x24 PNG (3x3 tiles: corners, edges, interior), relative to the world file; its pixels in the \
                fill color become the text background",
            )
            .when(has_style)
            .growing()
            .prefixed(STYLE_PREFIX),
         Element::button(CHOOSE_FRAME, "...", "Choose the frame image"),
      ];
      let mut fields = vec![Element::line(
         "name",
         "Name",
         self.style.clone().unwrap_or_default(),
      )];

      for (key, default) in STYLE_COLORS {
         let mut label = key.to_string();
         label[..1].make_ascii_uppercase();
         fields.push(Element::line(key, label, text(key)).with_hint(default));
      }

      fields.push(Element::number(
         "frames",
         "Shown for (frames)",
         number("frames", DEFAULT_FRAMES),
         1,
         MAX_BANNER_FRAMES,
      ));
      fields.push(Element::number(
         "slide",
         "Slides in (frames)",
         number("slide", DEFAULT_SLIDE),
         1,
         MAX_BANNER_SLIDE,
      ));
      let mut fields: Vec<Element> = fields
         .into_iter()
         .map(|field| field.when(has_style).prefixed(STYLE_PREFIX))
         .collect();
      fields.insert(1, Element::group(Kind::Row, "frame_row", frame));
      let mut parts = vec![
         Element::rows("styles", self.style.clone().unwrap_or_default(), rows),
         buttons(
            "style_buttons",
            [
               (ADD_STYLE, "Add", ""),
               ("remove_style", "Remove", "Only a style no location uses"),
            ],
         ),
      ];
      parts.extend(fields);
      let transition = choice_of(
         "transition",
         "Warp transition",
         locations::transition(&world),
         TRANSITIONS,
      )
      .with_tip("The transition of warps that name none (the Events tab sets a warp's own)");
      Element::group(
         Kind::Scroll,
         "styles_pane",
         vec![
            Element::section("world_section", "World", true, vec![transition]),
            Element::section("styles_section", "Banner styles", true, parts),
         ],
      )
      .wide(STYLES_WIDTH)
   }

   fn map_section(&self) -> Element {
      let world = &self.desk.world;
      let document = self.map.name.as_deref().and_then(|name| world.map(name).ok());
      let own = document
         .as_ref()
         .and_then(|document| locations::of_map(&document.data()).map(str::to_string));
      let file = world.file().data();
      let keys = locations::locations(&file).map(|(key, _)| key.clone());
      let keys = [String::new()].into_iter().chain(keys);
      Element::section(
         "map_section",
         "Map",
         true,
         vec![
            Element::group(
               Kind::Row,
               "map_row",
               vec![self.map.chooser("map", world), self.map.follow_check()],
            ),
            choice_of("map_location", "Location", &own.unwrap_or_default(), keys).when(document.is_some()),
         ],
      )
   }

   fn location_section(&self) -> Element {
      let world = self.desk.world.file().data();
      let row = |(key, location): (&String, &Json)| {
         Row::new(key.clone(), [format!("{key}: {}", locations::describe(location))])
      };
      let rows = locations::locations(&world).map(row).collect();
      let chosen = self.chosen_location();
      let has_location = chosen.is_some();
      let location = chosen.unwrap_or(Json::object([]));
      let text = |key: &str| location.get(key).map(plain).unwrap_or_default();
      let preview = location
         .get("preview")
         .filter(|preview| preview.as_object().is_some());
      let shows = preview.map_or(NO_PREVIEW.to_string(), |preview| {
         preview.get("show").map_or(PREVIEW_RULES[0].to_string(), plain)
      });
      let banners = locations::styles(&world).map(|(name, _)| name.clone());
      let banners = [String::new()].into_iter().chain(banners);
      let rules = [NO_PREVIEW].into_iter().chain(PREVIEW_RULES);
      let fields = [
         Element::line("key", "Key", self.location.clone().unwrap_or_default())
            .with_tip("What maps name; renaming it changes them too"),
         Element::line("name", "Banner text", text("name")),
         choice_of("banner", "Banner style", &text("banner"), banners),
         choice_of("preview", "Preview", &shows, rules)
            .with_tip("always: every time the player enters the location; first: on the first visit"),
      ];
      let fields = fields.map(|field| field.when(has_location).prefixed(LOCATION_PREFIX));
      let entries = locations::sequences(&world, self.location.as_deref().unwrap_or_default());
      let entry_row =
         |(index, entry): (usize, &Json)| Row::new(index.to_string(), [locations::describe_entry(entry)]);
      let entry_rows = entries.iter().enumerate().map(entry_row).collect();
      let sequence = self.sequence.map(|index| index.to_string()).unwrap_or_default();
      let entry = self.chosen_sequence();
      let path = entry
         .as_ref()
         .and_then(|entry| entry.get("sequence"))
         .map(plain)
         .unwrap_or_default();
      let when = entry
         .as_ref()
         .map(|entry| locations::conditions_of(entry).join(", "))
         .unwrap_or_default();
      let entry_fields = [
         Element::line("sequence", "Sequence", path),
         Element::line("when", "When", when)
            .with_hint("always (else e.g. night)")
            .with_tip("Encounter condition names (the world's), comma separated"),
      ];
      let mut parts = vec![
         Element::rows("locations", self.location.clone().unwrap_or_default(), rows).growing(),
         buttons(
            "location_buttons",
            [
               (ADD_LOCATION, "Add", ""),
               (
                  "remove_location",
                  "Remove",
                  "Its maps are in no location afterwards",
               ),
            ],
         ),
      ];
      parts.extend(fields);
      parts.push(Element::text(
         "sequences_title",
         "Preview sequences (the last whose conditions all hold plays)",
      ));
      parts.push(Element::rows("sequences", sequence, entry_rows).when(has_location));
      parts.push(buttons(
         "sequence_buttons",
         [
            (ADD_SEQUENCE, "Add...", "A capsule.sequence/1 file"),
            ("remove_sequence", "Remove", ""),
         ],
      ));
      parts.extend(entry_fields.map(|field| field.when(entry.is_some()).prefixed(LOCATION_PREFIX)));
      Element::section("location_section", "Locations", true, parts)
   }

   /// Looks for what is wrong, once for every change of the world.
   fn look(&mut self) {
      let key = self.desk.world.revisions().to_string();

      if self.seen == key {
         return;
      }

      self.seen = key;
      self.problems = match locations::diagnostics(&self.desk.world, None) {
         Ok(found) => {
            let line = |finding: &crate::worlds::Diagnostic| {
               format!("{}: {}", finding.severity.text(), finding.message)
            };
            found.iter().map(line).collect::<Vec<_>>().join("\n")
         }
         Err(problem) => format!("error: {}", problem.message()),
      };
   }
}

/// What a style field without a value is.
fn default_of(field: &str) -> Option<Json> {
   match field {
      "frames" => Some(DEFAULT_FRAMES.into()),
      "slide" => Some(DEFAULT_SLIDE.into()),
      _ => {
         let color = STYLE_COLORS.into_iter().find(|(key, _)| *key == field);
         color.map(|(_, color)| color.into())
      }
   }
}

impl Panel for LocationsPanel {
   fn id(&self) -> &'static str {
      "locations"
   }

   fn title(&self) -> &'static str {
      "Locations"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      self
         .desk
         .last_edited()
         .or_else(|| Some(self.desk.world.file().clone()))
   }

   fn shown(&mut self) {
      self.map.follow(&self.desk.game);
      self.refresh();
   }

   fn refresh(&mut self) {
      self.map.refresh(&self.desk.world);
      let count = {
         let world = self.desk.world.file().data();
         self
            .style
            .take_if(|name| locations::style(&world, name).is_none());
         self
            .location
            .take_if(|key| !locations::locations(&world).any(|(known, _)| known == key));
         locations::sequences(&world, self.location.as_deref().unwrap_or_default()).len()
      };
      self.sequence.take_if(|index| *index >= count);
      self.look();
   }

   fn form(&self) -> Element {
      let problems = match (self.problems.is_empty(), self.problems.contains("error: ")) {
         (true, _) => Element::note("problems", "No location problems."),
         (_, true) => Element::problem("problems", &self.problems),
         _ => Element::note("problems", &self.problems),
      };
      let right = Element::group(
         Kind::Scroll,
         "locations_pane",
         vec![self.map_section(), self.location_section(), problems],
      )
      .growing();
      Element::group(Kind::Split, "locations_page", vec![self.style_pane(), right])
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default();
      let chosen = (!text.is_empty()).then(|| text.to_string());

      match id {
         "transition" => {
            self.desk.edit("Set transition", |world| {
               locations::set_transition(world, Some(text))
            });
         }
         "styles" => self.style = chosen,
         ADD_STYLE => self.desk.ask_name(ADD_STYLE, "Banner style", "Name:", ""),
         "remove_style" => self.remove_style(),
         CHOOSE_FRAME if self.style.is_none() => self.desk.explain("Banner frame", "banner style"),
         CHOOSE_FRAME => {
            self
               .desk
               .ask_file(CHOOSE_FRAME, "Banner frame (24x24)", &["*.png", "*"]);
         }
         "locations" => self.choose_location(chosen),
         ADD_LOCATION => self.desk.ask(Ask::form(
            ADD_LOCATION,
            "Location",
            "OK",
            vec![
               Element::line("key", "Key (what maps name):", ""),
               Element::line("name", "Banner text:", ""),
            ],
         )),
         "remove_location" => self.remove_location(),
         "sequences" => self.sequence = text.parse().ok(),
         ADD_SEQUENCE if self.location.is_none() => {
            self.desk.explain("Add preview sequence", "location");
         }
         ADD_SEQUENCE => {
            self
               .desk
               .ask_file(ADD_SEQUENCE, "Preview sequence", &["*.json", "*"]);
         }
         "remove_sequence" => self.remove_sequence(),
         "map" => {
            if !text.is_empty() && self.map.name.as_deref() != Some(text) {
               self.map.choose(text, &self.desk.game);
               self.map.follows = false;
            }
         }
         FOLLOW => {
            self.map.follow_changed(&input, &self.desk.game);
         }
         "map_location" => self.set_of_map(chosen.as_deref()),
         _ => {
            if let Some(field) = id.strip_prefix(STYLE_PREFIX) {
               self.style_input(field, &input);
            } else if let Some(field) = id.strip_prefix(LOCATION_PREFIX) {
               self.location_input(field, &input);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let path = answer.value("path").filter(|path| !path.is_empty());

      match (id, path) {
         (ADD_STYLE, _) => {
            if let Some(name) = answer.name("name").map(str::to_string)
               && self.step("Add banner style", |world| {
                  locations::add_style(world, &name, &[])
               })
            {
               self.style = Some(name);
            }
         }
         (CHOOSE_FRAME, Some(path)) => self.set_style("frame", Some(path.into())),
         (ADD_LOCATION, _) => {
            if let (Some(key), Some(name)) = (answer.name("key"), answer.value("name"))
               && !stripped(name).is_empty()
            {
               self.add_location(key, name);
            }
         }
         (ADD_SEQUENCE, Some(path)) => {
            if let Some(key) = self.location.clone() {
               self.step("Add preview sequence", |world| {
                  locations::add_sequence(world, &key, path, &[]).map(|_| ())
               });
            }
         }
         _ => {}
      }
   }
}

/// The location of the map under the mouse.
pub fn hover_text(map: &MapContext, _cell: Cell, _attributes: i64) -> Outcome<Option<String>> {
   let location = map.document().and_then(|document| {
      let data = document.data();
      locations::of_map(&data).map(str::to_string)
   });
   let location = location.filter(|location| !location.is_empty());
   Ok(location.map(|location| format!("location {location}")))
}
