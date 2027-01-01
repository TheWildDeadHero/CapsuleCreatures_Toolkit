//! The Doors and draw order tab: the doors that open on every cell showing a metatile, and the rule that says which
//! of two objects is in front, with a picture of two.

use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, buttons, choice_of};
use super::order_view::{OrderView, SCREEN_ROWS, Stand};
use crate::compilers::world::rules::{ELEVATIONS, plain_text};
use crate::compilers::world::settings::ANY_TILESET;
use crate::json::Json;
use crate::python_text::stripped;
use crate::studio::GameRef;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::worlds::World;
use crate::worlds::{door_bindings, draw_order};

const NOTE: &str = "Every cell showing the metatile (on any layer) is the anchor (bottom-left cell) of the door. A \
                    warp's own door (Events tab) wins on its cell.";

/// Starts the id of a field of the draw order rule.
const FIELD_PREFIX: &str = "field:";

/// Starts the id of an elevation's base.
const BASE_PREFIX: &str = "base:";

/// Bases beside each other.
const BASES_PER_ROW: usize = 8;

/// The rule's fields that take any number, with their help.
const NUMBER_FIELDS: [(&str, &str); 4] = [
   ("bias", "Pixels added to the bottom edge first"),
   ("rows", "Rows counted from (the row is subtracted)"),
   ("row_step", "Sub-priority steps per row"),
   ("add", "Added last"),
];

/// The rule's fields that take powers of two, with their help.
const POWER_FIELDS: [(&str, &str); 2] = [
   ("row_pixels", "Pixels per row (a power of two)"),
   (
      "wrap",
      "Pixels of (edge + bias) kept (a power of two up to 256: a wrapping 8-bit screen row)",
   ),
];

/// The ids of the two objects' rows and elevations, and what they are called.
const STANDS: [(&str, &str, &str); 2] = [
   ("row_a", "level_a", "A (blue)"),
   ("row_b", "level_b", "B (orange)"),
];

/// The binding in the form.
#[derive(Clone, Debug, Default)]
struct BindingForm {
   tileset: String,
   metatile: String,
   door: String,
}

/// The Doors and draw order tab.
pub struct DoorsPanel {
   desk: Desk,
   /// The place of the binding chosen.
   chosen: Option<usize>,
   binding: BindingForm,
   preview: OrderView,
   /// The world's revision the binding's form was read at.
   seen: u64,
   /// The doors to pick from.
   doors: Vec<String>,
}

/// A field of the rule as a number.
fn number_of(rule: &Json, field: &str) -> i64 {
   rule.integer(field).unwrap_or_default()
}

impl DoorsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         chosen: None,
         binding: BindingForm {
            tileset: ANY_TILESET.to_string(),
            ..BindingForm::default()
         },
         preview: OrderView::default(),
         seen: 0,
         doors: Vec::new(),
      }
   }

   fn choose(&mut self, place: Option<usize>) {
      let world = self.desk.world.file().data();
      let binding = place.and_then(|place| door_bindings::of(&world).get(place));
      self.chosen = place.filter(|_| binding.is_some());

      if let Some(binding) = binding {
         let text = |key: &str, missing: &str| binding.get(key).map_or(missing.to_string(), plain_text);
         self.binding = BindingForm {
            tileset: text("tileset", ANY_TILESET),
            metatile: text("metatile", ""),
            door: text("door", ""),
         };
      }
   }

   fn chosen_for(&mut self, action: &str) -> Option<i64> {
      let chosen = self.chosen.and_then(|place| i64::try_from(place).ok());

      if chosen.is_none() {
         self.desk.explain(action, "door binding");
      }

      chosen
   }

   /// The metatiles of the tileset in the form, or of every one.
   fn metatiles(&self) -> Vec<String> {
      let world = &self.desk.world;
      let mut names: Vec<String> = Vec::new();

      for tileset in world.tileset_names() {
         if self.binding.tileset != ANY_TILESET && self.binding.tileset != tileset {
            continue;
         }

         for name in world.metatile_names(&tileset) {
            if !names.contains(&name) {
               names.push(name);
            }
         }
      }

      names
   }

   fn bindings(&self) -> Element {
      let world = self.desk.world.file().data();
      let row = |(place, binding): (usize, &Json)| {
         let text = |key: &str| binding.get(key).map(plain_text).unwrap_or_default();
         Row::new(place.to_string(), door_bindings::FIELDS.map(text))
      };
      let rows = door_bindings::of(&world).iter().enumerate().map(row).collect();
      let chosen = self.chosen.map(|place| place.to_string()).unwrap_or_default();
      let columns = ["Tileset", "Metatile", "Door"].map(|title| (title, Default::default()));
      let tilesets = [ANY_TILESET.to_string()]
         .into_iter()
         .chain(self.desk.world.tileset_names());
      let form = &self.binding;
      Element::group(
         Kind::Column,
         "bindings_pane",
         vec![
            Element::heading("bindings_heading", "Door bindings by metatile"),
            Element::text("note", NOTE),
            Element::table("bindings", chosen, columns, rows).growing(),
            choice_of("tileset", "Tileset", &form.tileset, tilesets),
            Element::line("metatile", "Metatile", &form.metatile).suggesting(self.metatiles()),
            Element::line("door", "Door", &form.door)
               .suggesting(self.doors.iter().cloned())
               .with_tip("A door asset (door:NAME) of the game's asset manifest"),
            buttons(
               "binding_buttons",
               [
                  ("add", "Add", "Bind the door to every cell showing the metatile"),
                  ("apply", "Apply", "Change the chosen binding to the form's"),
                  ("remove", "Remove", ""),
               ],
            ),
         ],
      )
      .wide(LIST_WIDTH)
   }

   fn order(&self) -> Element {
      let world = self.desk.world.file().data();
      let rule = draw_order::rule(&world);
      let state = if draw_order::is_set(&world) {
         "The world states its rule."
      } else {
         "The world states no rule: the engine's default (lower on screen in front)."
      };
      let mut parts = vec![
         Element::heading("order_heading", "Object draw order"),
         Element::text("state", state),
      ];
      parts.extend(NUMBER_FIELDS.map(|(field, tip)| {
         let (lowest, highest) = draw_order::range(field);
         let id = format!("{FIELD_PREFIX}{field}");
         Element::number(id, field, number_of(&rule, field), lowest, highest).with_tip(tip)
      }));
      parts.extend(POWER_FIELDS.map(|(field, tip)| {
         let (_, highest) = draw_order::range(field);
         let powers = std::iter::successors(Some(1i64), |power| Some(power * 2));
         let powers = powers
            .take_while(|power| *power <= highest)
            .map(|power| power.to_string());
         let value = number_of(&rule, field).to_string();
         choice_of(&format!("{FIELD_PREFIX}{field}"), field, &value, powers).with_tip(tip)
      }));
      parts.push(Element::text(
         "bases_label",
         "Base per elevation (added first; higher draws behind)",
      ));

      let (lowest, highest) = draw_order::range(draw_order::BASE_KEY);
      let bases = rule.entries(draw_order::BASE_KEY);
      let base = |elevation: usize| {
         let value = bases
            .get(elevation)
            .and_then(Json::as_integer)
            .unwrap_or_default();
         let id = format!("{BASE_PREFIX}{elevation}");
         Element::number(id, format!("{elevation}:"), value, lowest, highest)
      };
      let elevations: Vec<usize> = (0..ELEVATIONS).collect();
      parts.extend(
         elevations
            .chunks(BASES_PER_ROW)
            .enumerate()
            .map(|(row, elevations)| {
               let bases = elevations.iter().map(|elevation| base(*elevation)).collect();
               Element::group(Kind::Row, format!("bases_{row}"), bases)
            }),
      );
      parts.push(Element::button(
         "reset",
         "Reset to the default rule",
         "Remove the world's rule: lower on screen in front",
      ));
      Element::group(Kind::Scroll, "order_pane", parts).growing()
   }

   fn picture(&self) -> Element {
      let stand = |(at, (row, level, name)): (usize, (&str, &str, &str))| {
         let Stand { row: feet, elevation } = self.preview.stands[at];
         Element::group(
            Kind::Row,
            format!("stand_{row}"),
            vec![
               Element::text(format!("name_{row}"), name),
               Element::number(row, "row", feet, 0, SCREEN_ROWS - 1),
               Element::number(level, "elevation", elevation, 0, ELEVATIONS as i64 - 1),
            ],
         )
      };
      let mut parts = vec![Element::heading("preview_heading", "Preview: two objects")];
      parts.extend(STANDS.into_iter().enumerate().map(stand));
      parts.push(Element::new(Kind::Canvas, "preview", "Preview: two objects"));
      parts.push(match self.preview.verdict() {
         Ok(text) => Element::text("verdict", text),
         Err(problem) => Element::problem("verdict", problem.message()),
      });
      Element::group(Kind::Scroll, "preview_pane", parts).growing()
   }

   fn change_rule(&mut self, id: &str, input: &Input) {
      let Some(value) = input.number() else {
         return;
      };
      let rule = draw_order::rule(&self.desk.world.file().data());

      if let Some(field) = id.strip_prefix(FIELD_PREFIX) {
         if rule.integer(field) != Some(value) {
            self
               .desk
               .edit("Draw order", |world| draw_order::set(world, field, value.into()));
         }
      } else if let Some(elevation) = id
         .strip_prefix(BASE_PREFIX)
         .and_then(|text| text.parse::<usize>().ok())
      {
         let base = rule.entries(draw_order::BASE_KEY).get(elevation);

         if base.and_then(Json::as_integer) != Some(value) {
            self.desk.edit("Draw order", |world| {
               draw_order::set_base(world, elevation as i64, value)
            });
         }
      }
   }

   /// Moves one of the two objects of the picture. Tells whether the input was for one.
   fn move_stand(&mut self, id: &str, input: &Input) -> bool {
      let Some(at) = STANDS
         .iter()
         .position(|(row, level, _)| [*row, *level].contains(&id))
      else {
         return false;
      };
      let stand = &mut self.preview.stands[at];

      if let Some(value) = input.number() {
         let place = if id == STANDS[at].0 {
            &mut stand.row
         } else {
            &mut stand.elevation
         };
         *place = value;
      }

      true
   }
}

impl Panel for DoorsPanel {
   fn id(&self) -> &'static str {
      "doors_draw_order"
   }

   fn title(&self) -> &'static str {
      "Doors and draw order"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn shown(&mut self) {
      self.doors = door_bindings::door_keys(&self.desk.world);
      self.refresh();
   }

   fn refresh(&mut self) {
      let now = self.desk.world.file().edits();

      if now != self.seen {
         self.seen = now;
         self.choose(self.chosen);
      }

      self.preview.read(&self.desk.world.file().data());
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "doors_page",
         vec![self.bindings(), self.order(), self.picture()],
      )
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == "preview").then_some(&mut self.preview)
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = || input.text().unwrap_or_default().to_string();
      let BindingForm {
         tileset,
         metatile,
         door,
      } = self.binding.clone();
      let (metatile, door) = (stripped(&metatile).to_string(), stripped(&door).to_string());

      match id {
         "bindings" => self.choose(input.text().and_then(|key| key.parse().ok())),
         "tileset" => self.binding.tileset = text(),
         "metatile" => self.binding.metatile = text(),
         "door" => self.binding.door = text(),
         "add" => {
            let added = self.desk.edit("Add door binding", |world| {
               door_bindings::add(world, &tileset, &metatile, &door)
            });
            self.chosen = added.or(self.chosen);
         }
         "apply" => {
            if let Some(place) = self.chosen_for("Apply door binding") {
               let fields = [
                  ("tileset", tileset.as_str()),
                  ("metatile", metatile.as_str()),
                  ("door", door.as_str()),
               ];
               self
                  .desk
                  .edit("Door binding", |world| door_bindings::set(world, place, &fields));
            }
         }
         "remove" => {
            if let Some(place) = self.chosen_for("Remove door binding") {
               self
                  .desk
                  .edit("Remove door binding", |world| door_bindings::remove(world, place));
            }
         }
         "reset" => {
            self.desk.edit("Draw order", |world| {
               draw_order::reset(world);
               Ok(())
            });
         }
         _ => {
            if !self.move_stand(id, &input) {
               self.change_rule(id, &input);
            }
         }
      }
   }
}
