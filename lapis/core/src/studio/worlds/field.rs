//! The Field tab: the names that field actions and fades go by, what each map says to them, the darkness levels, the
//! fade rules and the flight points.

use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, choice_of, choices, name_checks, names_after, verdict};
use crate::compilers::event_compiler::DIRECTIONS;
use crate::compilers::world::rules::{
   Darkness, FADE_COLORS, FlightPoint, MAX_BRIGHTNESS, MAX_COORDINATE, MAX_FLIGHT_LABEL, MAX_LIT_HALF,
   MIN_COORDINATE,
};
use crate::error::Outcome;
use crate::json::Json;
use crate::python_text::stripped;
use crate::studio::GameRef;
use crate::studio::form::{CellForm, Choice, Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::worlds::World;
use crate::worlds::field::map_traits::{self, MapTraits};
use crate::worlds::field::names::{self, NameList};
use crate::worlds::field::{check_movement, darkness, fade_rules, flight_points};

const NOTE: &str = "Field actions are used on what the walker faces: a behavior (water), or a map object of a kind \
                    (a bush). Menu actions may need the map to carry a tag (a dark cave). A dark map draws a lit \
                    box around the walker (0: lit). Leaving an escape point (outdoors) for a map that is not one \
                    records where `escape` returns to. Flight points are the flight menu's places; `flight record \
                    NAME` marks one visited. A warp's fade is black unless a fade rule matches its maps' kinds (the \
                    first that matches wins).";

/// The name lists with their titles and what a name is called.
const LISTS: [(NameList, &str, &str); 3] = [
   (NameList::ObjectKinds, "Object kinds", "object kind"),
   (NameList::MapTags, "Map tags", "map tag"),
   (NameList::MapKinds, "Map kinds", "map kind"),
];

/// What the ids of a name list's elements start with; the list's place follows.
const NAMES_PREFIX: &str = "names";
const ADD_NAME_PREFIX: &str = "add_name";
const RENAME_PREFIX: &str = "rename_name";
const REMOVE_PREFIX: &str = "remove_name";

/// The question for a new flight point's name.
const ADD_FLIGHT: &str = "add_flight";

/// What a rule's side shows when it matches any kind.
const ANY_KIND: &str = "(any)";

/// What a map without a kind shows.
const NO_KIND: &str = "(none)";

/// What a new darkest level takes off the last one's lit box, pixels.
const NEW_LEVEL_STEP: i64 = 8;

/// The Field tab.
pub struct FieldPanel {
   desk: Desk,
   /// The name chosen in each list.
   names: [Option<String>; LISTS.len()],
   map: Option<String>,
   rule: Option<usize>,
   flight: Option<String>,
}

/// A choice of a map kind, or none.
fn kind_choices(none: &str, kinds: &[String]) -> Vec<Choice> {
   let nothing = Choice {
      key: String::new(),
      label: none.to_string(),
   };
   [nothing].into_iter().chain(choices(kinds)).collect()
}

/// The color of a rule's fade; the first one when it names none that exists.
fn color_of(rule: &Json, side: &str) -> &'static str {
   let given = rule.text(side);
   let known = FADE_COLORS.into_iter().find(|color| Some(*color) == given);
   known.unwrap_or(FADE_COLORS[0])
}

impl FieldPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      let mut panel = Self {
         desk: Desk::new(game, world),
         names: Default::default(),
         map: None,
         rule: None,
         flight: None,
      };
      panel.refresh();
      panel
   }

   fn traits(&self) -> Option<MapTraits> {
      let map = self.desk.world.map(self.map.as_ref()?).ok()?;
      let traits = MapTraits::of(&map.data());
      Some(traits)
   }

   fn points(&self) -> Vec<FlightPoint> {
      flight_points::of(&self.desk.world.file().data())
   }

   fn chosen_point(&self) -> Option<FlightPoint> {
      let name = self.flight.as_ref()?;
      self.points().into_iter().find(|point| point.name == *name)
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn name_list(&self, place: usize) -> Element {
      let (list, title, _) = LISTS[place];
      let names = list.of(&self.desk.world.file().data());
      let rows = names.iter().map(|name| Row::new(name, [name])).collect();
      let chosen = self.names[place].as_deref().unwrap_or_default();
      let button =
         |prefix: &str, label: &str, tip: &str| Element::button(format!("{prefix}:{place}"), label, tip);
      Element::group(
         Kind::Column,
         format!("names_pane:{place}"),
         vec![
            Element::heading(format!("names_heading:{place}"), title),
            Element::rows(format!("{NAMES_PREFIX}:{place}"), chosen, rows).growing(),
            Element::group(
               Kind::Row,
               format!("names_buttons:{place}"),
               vec![
                  button(ADD_NAME_PREFIX, "Add...", ""),
                  button(
                     RENAME_PREFIX,
                     "Rename...",
                     "Rename it; the maps follow (the battle field actions on save, the fade rules)",
                  ),
                  button(
                     REMOVE_PREFIX,
                     "Remove",
                     "Refused while a map, a field action or a fade rule names it",
                  ),
               ],
            ),
         ],
      )
      .growing()
   }

   fn map_box(&self) -> Element {
      let world = self.desk.world.file().data();
      let has_map = self.traits().is_some();
      let traits = self.traits().unwrap_or_default();
      let kinds = NameList::MapKinds.of(&world);
      let kind = traits
         .kind
         .filter(|kind| kinds.contains(kind))
         .unwrap_or_default();
      let mut kind_choice = Element::choice("map_kind", "Kind", kind, Vec::<(String, String)>::new());
      kind_choice.choices = kind_choices(NO_KIND, &kinds);
      let map = self.map.as_deref().unwrap_or_default();
      Element::group(
         Kind::Column,
         "map_pane",
         vec![
            Element::heading("map_heading", "Map"),
            choice_of("map", "Map", map, self.desk.world.map_names()),
            Element::number(
               "darkness",
               "Darkness",
               traits.darkness,
               0,
               darkness::darkest(&world),
            )
            .lowest_as("0 (lit)")
            .when(has_map),
            Element::text("tags_label", "Tags"),
            name_checks("tags", &NameList::MapTags.of(&world), &traits.tags, has_map),
            Element::check(
               "escape",
               "Escape point (outdoors: `escape` returns to where the walker left it)",
               traits.is_escape_point,
            )
            .when(has_map),
            kind_choice.when(has_map),
         ],
      )
      .growing()
   }

   fn darkness_box(&self) -> Element {
      let world = self.desk.world.file().data();
      let levels = darkness::levels(&world);
      let count = levels.len();
      let note = if darkness::are_default(&world) {
         "The engine's default levels (the world states none: an edit writes them out).".to_string()
      } else {
         format!(
            "{count} levels: a map's darkness and `darkness N;` go up to {count}; a level is kept across a save \
             until the next map."
         )
      };
      let row = |(place, level): (usize, &Darkness)| {
         let number = (place + 1).to_string();
         Row::new(
            &number,
            [&number, &level.lit.to_string(), &level.brightness.to_string()],
         )
      };
      let columns = [
         ("Level", CellForm::Text),
         ("Lit half size (px)", CellForm::Edit),
         ("Brightness (0-16)", CellForm::Edit),
      ];
      let rows = levels.iter().enumerate().map(row).collect();
      Element::group(
         Kind::Column,
         "darkness_pane",
         vec![
            Element::heading("darkness_heading", "Darkness levels"),
            Element::table("levels", "", columns, rows).growing(),
            Element::text("levels_note", note),
            buttons(
               "level_buttons",
               [
                  ("add_level", "Add level", "A darker level after the others"),
                  (
                     "remove_level",
                     "Remove darkest",
                     "Refused while a map is that dark",
                  ),
               ],
            ),
         ],
      )
      .growing()
   }

   fn flight_box(&self) -> Element {
      let rows = self
         .points()
         .iter()
         .map(|point| Row::new(&point.name, [&point.name]))
         .collect();
      let has_point = self.chosen_point().is_some();
      let point = self.chosen_point().unwrap_or(FlightPoint {
         name: String::new(),
         label: String::new(),
         map: String::new(),
         x: 0,
         y: 0,
         facing: 0,
      });
      let coordinate =
         |id: &str, label: &str, value| Element::number(id, label, value, MIN_COORDINATE, MAX_COORDINATE);
      let cell = vec![
         coordinate("flight:x", "Cell (x, y)", point.x).when(has_point),
         coordinate("flight:y", "", point.y).when(has_point),
      ];
      let form = vec![
         Element::line("flight:label", "Label", &point.label).when(has_point),
         choice_of("flight:map", "Lands on", &point.map, self.desk.world.map_names()).when(has_point),
         Element::group(Kind::Row, "flight_cell", cell),
         choice_of("flight:facing", "Facing", DIRECTIONS[point.facing], DIRECTIONS).when(has_point),
      ];
      let points = vec![
         Element::rows("flights", self.flight.as_deref().unwrap_or_default(), rows).growing(),
         Element::group(Kind::Column, "flight_form", form).growing(),
         Element::group(
            Kind::Column,
            "flight_buttons",
            vec![
               Element::button("new_flight", "Add...", "A flight point on the map shown above"),
               Element::button("remove_flight", "Remove", ""),
            ],
         ),
      ];
      Element::group(
         Kind::Column,
         "flight_pane",
         vec![
            Element::heading("flight_heading", "Flight points"),
            Element::group(Kind::Row, "flight_row", points).growing(),
         ],
      )
      .growing()
   }

   fn rules_box(&self) -> Element {
      let world = self.desk.world.file().data();
      let kinds = NameList::MapKinds.of(&world);
      let row = |(place, rule): (usize, &Json)| {
         let [from, to] = fade_rules::SIDES.map(|side| {
            let kind = rule
               .text(side)
               .filter(|kind| kinds.iter().any(|known| known == kind));
            kind.unwrap_or_default()
         });
         let [out, into] = fade_rules::COLORS.map(|side| color_of(rule, side));
         Row::new(place.to_string(), [from, to, out, into])
      };
      let rows = fade_rules::of(&world).iter().enumerate().map(row).collect();
      let side = || CellForm::Choice(kind_choices(ANY_KIND, &kinds));
      let color = || CellForm::Choice(choices(FADE_COLORS));
      let columns = [
         ("From kind", side()),
         ("To kind", side()),
         ("Fade out", color()),
         ("Fade in", color()),
      ];
      let chosen = self.rule.map(|rule| rule.to_string()).unwrap_or_default();
      Element::group(
         Kind::Column,
         "rules_pane",
         vec![
            Element::heading(
               "rules_heading",
               "Fade rules (the first that matches a warp's maps' kinds)",
            ),
            Element::group(
               Kind::Row,
               "rules_row",
               vec![
                  Element::table("rules", chosen, columns, rows).growing(),
                  Element::group(
                     Kind::Column,
                     "rule_buttons",
                     vec![
                        Element::button("add_rule", "Add", "Any kind to any kind, white out and in"),
                        Element::button("remove_rule", "Remove", ""),
                        Element::button("rule_up", "Up", "Earlier: checked first"),
                        Element::button("rule_down", "Down", ""),
                     ],
                  ),
               ],
            )
            .growing(),
         ],
      )
      .growing()
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn change_map(&mut self, label: &str, change: impl FnOnce(&mut Json, &Json) -> Outcome<()>) {
      let world = Rc::clone(&self.desk.world);
      let Some(map) = self.map.as_ref().and_then(|name| world.map(name).ok()) else {
         return;
      };
      self.desk.step(label, &map, || {
         map.edit(label, |map| change(map, &world.file().data()))
      });
   }

   fn change_trait(&mut self, id: &str, input: &Input) {
      let Some(traits) = self.traits() else {
         return;
      };

      match id {
         "darkness" => {
            if let Some(level) = input.number().filter(|level| *level != traits.darkness) {
               self.change_map("Map darkness", |map, world| {
                  map_traits::set_darkness(map, world, level)
               });
            }
         }
         "tags" => {
            let known = NameList::MapTags.of(&self.desk.world.file().data());

            if let Some(tags) = names_after(&known, &traits.tags, input) {
               self.change_map("Map tags", |map, world| map_traits::set_tags(map, world, &tags));
            }
         }
         "escape" => self.change_map("Escape point", |map, world| {
            map_traits::set_escape_point(map, world, input.flag())
         }),
         _ => {
            let kind = input.text().filter(|kind| !kind.is_empty());

            if kind != traits.kind.as_deref() {
               self.change_map("Map kind", |map, world| map_traits::set_kind(map, world, kind));
            }
         }
      }
   }

   fn change_level(&mut self, row: &str, column: usize, text: &str) {
      let field = column
         .checked_sub(1)
         .and_then(|place| darkness::FIELDS.get(place));
      let (Some(field), Ok(level), Ok(value)) = (field, row.parse::<i64>(), stripped(text).parse::<i64>())
      else {
         return;
      };
      let levels = darkness::levels(&self.desk.world.file().data());
      let old = usize::try_from(level - 1)
         .ok()
         .and_then(|place| levels.get(place))
         .map(|level| {
            if *field == darkness::FIELDS[0] {
               level.lit
            } else {
               level.brightness
            }
         });

      if old != Some(value) {
         self.desk.edit("Darkness level", |world| {
            darkness::set(world, level, field, value)
         });
      }
   }

   fn add_level(&mut self) {
      let last = darkness::levels(&self.desk.world.file().data())
         .last()
         .copied()
         .unwrap_or(Darkness {
            lit: MAX_LIT_HALF,
            brightness: MAX_BRIGHTNESS,
         });
      let lit = (last.lit - NEW_LEVEL_STEP).max(0);
      self.desk.edit("Add darkness level", |world| {
         darkness::add(world, lit, last.brightness)
      });
   }

   fn change_rule(&mut self, row: &str, column: usize, text: &str) {
      let Ok(place) = row.parse::<usize>() else {
         return;
      };
      let fields = [
         fade_rules::SIDES[0],
         fade_rules::SIDES[1],
         fade_rules::COLORS[0],
         fade_rules::COLORS[1],
      ];
      let rules = fade_rules::of(&self.desk.world.file().data());
      let (Some(field), Some(rule)) = (fields.get(column), rules.get(place)) else {
         return;
      };
      let value = Some(text).filter(|text| !text.is_empty());
      let old = if fade_rules::SIDES.contains(field) {
         rule.text(field)
      } else {
         Some(rule.text(field).unwrap_or(FADE_COLORS[0]))
      };
      self.rule = Some(place);

      if old != value {
         self.desk.edit("Fade rule", |world| {
            fade_rules::set(world, place as i64, field, value)
         });
      }
   }

   /// The rule chosen, or a word on why the action does nothing.
   fn rule_for(&mut self, action: &str) -> Option<i64> {
      if self.rule.is_none() {
         self.desk.explain(action, "fade rule");
      }

      self.rule.map(|rule| rule as i64)
   }

   fn move_rule(&mut self, by: isize) {
      if let Some(rule) = self.rule_for("Move fade rule") {
         let moved = self
            .desk
            .edit("Move fade rule", |world| fade_rules::shift(world, rule, by));
         self.rule = moved.or(self.rule);
      }
   }

   fn change_flight(&mut self, field: &str, input: &Input) {
      let Some(point) = self.chosen_point() else {
         return;
      };
      let text = input.text().unwrap_or_default();
      let (old, value): (Json, Json) = match field {
         "x" | "y" => {
            let Some(value) = input.number() else {
               return;
            };
            let old = if field == "x" { point.x } else { point.y };
            (old.into(), value.into())
         }
         "label" => {
            let label: String = text.chars().take(MAX_FLIGHT_LABEL).collect();
            (point.label.into(), label.into())
         }
         "map" => (point.map.into(), text.into()),
         _ => (DIRECTIONS[point.facing].into(), text.into()),
      };

      if old != value {
         self.desk.edit("Flight point", |world| {
            flight_points::set(world, &point.name, field, value)
         });
      }
   }

   fn remove_flight(&mut self) {
      let Some(name) = self.flight.clone() else {
         self.desk.explain("Remove flight point", "flight point");
         return;
      };
      self
         .desk
         .edit("Remove flight point", |world| flight_points::remove(world, &name));
   }

   /// An action of a name list: its button's name before the list's place.
   fn name_action(&mut self, action: &str, place: usize) {
      let (list, _, what) = LISTS[place];
      let chosen = self.names[place].clone();

      match (action, chosen) {
         (ADD_NAME_PREFIX, _) => self.desk.ask_name(
            &format!("{ADD_NAME_PREFIX}:{place}"),
            &format!("Add {what}"),
            "Name (lower case):",
            "",
         ),
         (RENAME_PREFIX, Some(name)) => self.desk.ask_name(
            &format!("{RENAME_PREFIX}:{place}"),
            &format!("Rename {what}"),
            "New name:",
            &name,
         ),
         (RENAME_PREFIX, None) => self.desk.explain(&format!("Rename {what}"), what),
         (_, Some(name)) => {
            let world = Rc::clone(&self.desk.world);
            self
               .desk
               .step("Remove name", world.file(), || names::remove(&world, list, &name));
         }
         (_, None) => self.desk.explain("Remove name", "name"),
      }
   }

   fn list_input(&mut self, id: &str, input: &Input) {
      let Some((action, place)) = id
         .split_once(':')
         .and_then(|(action, place)| Some((action, place.parse::<usize>().ok()?)))
         .filter(|(_, place)| *place < LISTS.len())
      else {
         return;
      };

      if action == NAMES_PREFIX {
         self.names[place] = input.text().filter(|name| !name.is_empty()).map(str::to_string);
      } else {
         self.name_action(action, place);
      }
   }
}

impl Panel for FieldPanel {
   fn id(&self) -> &'static str {
      "map_field"
   }

   fn title(&self) -> &'static str {
      "Field"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let world = self.desk.world.file().data();

      for (chosen, (list, ..)) in self.names.iter_mut().zip(LISTS) {
         let names = list.of(&world);
         chosen.take_if(|name| !names.contains(name));
      }

      let maps = self.desk.world.map_names();
      let wanted = self.map.take().or_else(|| self.desk.game.chosen_map());
      self.map = wanted
         .filter(|map| maps.contains(map))
         .or_else(|| maps.first().cloned());
      let rules = fade_rules::of(&world).len();
      self.rule.take_if(|rule| *rule >= rules);
      drop(world);

      let points = self.points();
      let is_there = |name: &String| points.iter().any(|point| point.name == *name);
      self.flight = self
         .flight
         .take()
         .filter(is_there)
         .or_else(|| points.first().map(|point| point.name.clone()));
   }

   fn form(&self) -> Element {
      let lists = (0..LISTS.len()).map(|place| self.name_list(place)).collect();
      Element::group(
         Kind::Scroll,
         "field_page",
         vec![
            Element::text("note", NOTE),
            Element::group(Kind::Split, "name_lists", lists),
            Element::group(
               Kind::Split,
               "map_and_levels",
               vec![self.map_box(), self.darkness_box()],
            ),
            Element::group(
               Kind::Split,
               "flights_and_rules",
               vec![self.flight_box(), self.rules_box()],
            ),
            verdict(&check_movement(&self.desk.world.file().data())),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = || input.text().filter(|text| !text.is_empty()).map(str::to_string);

      match (id, &input) {
         ("map", _) => self.map = text().or(self.map.take()),
         ("darkness" | "tags" | "escape" | "map_kind", _) => self.change_trait(id, &input),
         ("levels", Input::EditCell(row, column, text)) => self.change_level(row, *column, text),
         ("add_level", _) => self.add_level(),
         ("remove_level", _) => {
            let world = Rc::clone(&self.desk.world);
            self.desk.step("Remove darkness level", world.file(), || {
               darkness::remove_darkest(&world)
            });
         }
         ("rules", Input::EditCell(row, column, text)) => self.change_rule(row, *column, text),
         ("rules", _) => self.rule = text().and_then(|rule| rule.parse().ok()),
         ("add_rule", _) => {
            let added = self.desk.edit("Add fade rule", fade_rules::add);
            self.rule = added.or(self.rule);
         }
         ("remove_rule", _) => {
            if let Some(rule) = self.rule_for("Remove fade rule") {
               self
                  .desk
                  .edit("Remove fade rule", |world| fade_rules::remove(world, rule));
            }
         }
         ("rule_up", _) => self.move_rule(-1),
         ("rule_down", _) => self.move_rule(1),
         ("flights", _) => self.flight = text(),
         ("new_flight", _) => match self.map {
            Some(_) => {
               self
                  .desk
                  .ask_name(ADD_FLIGHT, "Add flight point", "Name (lower case):", "");
            }
            None => self.desk.explain("Add flight point", "map"),
         },
         ("remove_flight", _) => self.remove_flight(),
         _ => match id.strip_prefix("flight:") {
            Some(field) => self.change_flight(field, &input),
            None => self.list_input(id, &input),
         },
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(name) = answer.value("name") else {
         return;
      };

      if id == ADD_FLIGHT {
         let name = stripped(name).to_string();
         let point = FlightPoint {
            name: name.clone(),
            label: String::new(),
            map: self.map.clone().unwrap_or_default(),
            x: MIN_COORDINATE,
            y: MIN_COORDINATE,
            facing: 0,
         };
         self
            .desk
            .edit("Add flight point", |world| flight_points::add(world, &point));
         return;
      }

      let Some((action, (list, _, what))) = id
         .split_once(':')
         .and_then(|(action, place)| Some((action, *LISTS.get(place.parse::<usize>().ok()?)?)))
      else {
         return;
      };

      if action == ADD_NAME_PREFIX {
         self
            .desk
            .edit(&format!("Add {what}"), |world| names::add(world, list, name));
      } else {
         let place = LISTS
            .iter()
            .position(|(other, ..)| *other == list)
            .unwrap_or_default();
         let old = self.names[place].clone().unwrap_or_default();
         let world = Rc::clone(&self.desk.world);
         self.desk.step(&format!("Rename {what}"), world.file(), || {
            names::rename(&world, list, &old, name)
         });
      }
   }
}
