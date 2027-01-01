//! The box with a movement's settings: only the ones the chosen movement takes are shown.

use crate::compilers::event_compiler::DIRECTIONS;
use crate::json::{Json, plain};
use crate::map_contents::objects::{self, DELAYS, PACES};
use crate::studio::form::{Element, Input, Kind};
use crate::studio::worlds::choice_of;

/// Entries of a table of directions: a movement draws from all of them or from the first two.
const TABLE: usize = 4;
const TWO: usize = 2;

/// What is meant when a setting is left out.
const DEFAULT_FACING: &str = "up";
const DEFAULT_PACE: &str = "walk";

/// Any cell a mirror may enter: it keeps to no terrain.
const ANYWHERE: &str = "";

/// Starts the ids of the table's choosers.
const TABLE_PREFIX: &str = "table:";

/// The settings that are on or off, with their texts.
const FLAGS: [(&str, &str); 3] = [
   ("watch_runner", "turns to a running player in its sight"),
   ("clockwise", "turns clockwise"),
   ("keep_facing", "keeps a facing a script gives it"),
];

/// A movement's settings as the box shows them.
pub(super) struct Settings {
   takes: &'static [&'static str],
   /// How many entries of the table count.
   count: usize,
   table: [String; TABLE],
   delays: String,
   facing: String,
   keep_to: String,
   pace: String,
   on: Vec<String>,
}

impl Settings {
   /// The settings of an object, with what is meant by those it leaves out.
   pub(super) fn of(movement: &str, given: Option<&Json>) -> Self {
      let takes = objects::settings_of(movement);
      let has_legs = takes.contains(&"legs");
      let none = Json::object([]);
      let given = given.filter(|given| given.as_object().is_some()).unwrap_or(&none);
      let text = |key: &str, without: &str| given.get(key).map_or(without.to_string(), plain);
      let listed = given.entries(if has_legs { "legs" } else { "choices" });
      let table = std::array::from_fn(|place| listed.get(place).map_or(DIRECTIONS[place].to_string(), plain));
      let is_on = |(key, _): &(&str, &str)| given.get(key).and_then(Json::as_bool) == Some(true);
      Self {
         takes,
         count: if listed.len() == TWO { TWO } else { TABLE },
         table,
         delays: text("delays", DELAYS[0]),
         facing: text("facing", DEFAULT_FACING),
         keep_to: text("keep_to", ANYWHERE),
         pace: text("pace", DEFAULT_PACE),
         on: FLAGS
            .iter()
            .filter(|flag| is_on(flag))
            .map(|(key, _)| key.to_string())
            .collect(),
      }
   }

   fn takes(&self, key: &str) -> bool {
      self.takes.contains(&key)
   }

   /// The settings to store; what is meant anyway is left out.
   pub(super) fn stored(&self) -> Option<Json> {
      let mut stored = Json::object([]);

      if self.takes("choices") && self.table[..self.count] != DIRECTIONS {
         stored.set("choices", Json::array(self.table[..self.count].iter().cloned()));
      }

      if self.takes("legs") {
         stored.set("legs", Json::array(self.table.iter().cloned()));
      }

      let texts = [
         ("delays", &self.delays, DELAYS[0]),
         ("facing", &self.facing, DEFAULT_FACING),
         ("keep_to", &self.keep_to, ANYWHERE),
         ("pace", &self.pace, DEFAULT_PACE),
      ];

      for (key, text, without) in texts {
         if self.takes(key) && text != without {
            stored.set(key, text.as_str());
         }
      }

      for (key, _) in FLAGS {
         if self.takes(key) && self.on.iter().any(|on| on == key) {
            stored.set(key, true);
         }
      }

      stored.is_true().then_some(stored)
   }

   /// Takes what the user changed. Tells whether it is one of the settings.
   pub(super) fn change(&mut self, id: &str, input: &Input) -> bool {
      let text = input.text().unwrap_or_default().to_string();
      let entry = id.strip_prefix(TABLE_PREFIX);
      let entry = entry.and_then(|place| self.table.get_mut(place.parse::<usize>().ok()?));

      if let Some(entry) = entry {
         *entry = text;
         return true;
      }

      match id {
         "count" => self.count = text.parse().unwrap_or(TABLE).clamp(TWO, TABLE),
         "delays" => self.delays = text,
         "facing" => self.facing = text,
         "keep_to" => self.keep_to = text,
         "pace" => self.pace = text,
         _ if FLAGS.iter().any(|(key, _)| *key == id) => {
            self.on.retain(|on| on != id);
            self.on.extend(input.flag().then(|| id.to_string()));
         }
         _ => return false,
      }

      true
   }

   /// The box; nothing for a movement without settings.
   pub(super) fn elements(&self, vehicles: &[String]) -> Vec<Element> {
      let has_legs = self.takes("legs");
      let mut shown = Vec::new();

      if self.takes("choices") {
         let count = self.count.to_string();
         shown.push(
            choice_of(
               "count",
               "Choose from",
               &count,
               [TWO, TABLE].map(|count| count.to_string()),
            )
            .with_tip("A turn draws one of 2 or 4 directions (4 may repeat one to weight it)"),
         );
      }

      if has_legs || self.takes("choices") {
         let entry = |(place, direction): (usize, &String)| {
            let label = match place {
               0 if has_legs => "Legs",
               0 => "Choices",
               _ => "",
            };
            choice_of(&format!("{TABLE_PREFIX}{place}"), label, direction, DIRECTIONS)
               .when(has_legs || place < self.count)
         };
         let entries = self.table.iter().enumerate().map(entry).collect();
         shown.push(Element::group(Kind::Row, "table", entries));
      }

      let vehicles = [ANYWHERE.to_string()].into_iter().chain(vehicles.iter().cloned());
      let rest = [
         choice_of("delays", "Delays", &self.delays, DELAYS)
            .with_tip("medium: 32-128 frames between turns; short: 32-80"),
         choice_of("facing", "Reference facing", &self.facing, DIRECTIONS)
            .with_tip("The player's moves are turned by the angle from the player's facing at spawn to this"),
         choice_of("keep_to", "Keeps to", &self.keep_to, vehicles)
            .with_tip("The vehicle class whose terrain the mirror keeps to (none: any cell it may enter)"),
         choice_of("pace", "Pace", &self.pace, PACES),
      ];
      shown.extend(rest.into_iter().filter(|element| self.takes(&element.id)));
      let flags = FLAGS.into_iter().filter(|(key, _)| self.takes(key));
      shown.extend(flags.map(|(key, text)| {
         let is_on = self.on.iter().any(|on| on == key);
         Element::check(key, text, is_on)
      }));
      shown
   }
}
