//! The fields of the chosen object.

use super::*;
use crate::compilers::event_compiler::{DIRECTIONS, MAX_CELL, MAX_ELEVATION, MIN_CELL};
use crate::map_contents::objects::{FREQUENCIES, MAX_RANGE, MAX_SIGHT, SPEEDS, TRIGGERS};
use crate::studio::worlds::choice_of;

/// Movement options beside each other.
const OPTIONS_PER_ROW: usize = 3;

/// The movement options: their name, text and help.
const OPTION_TEXTS: [(&str, &str, &str); 5] = [
   ("walk_anim", "walk anim", "animates while moving"),
   ("step_anim", "step anim", "animates while standing"),
   ("direction_fix", "fixed facing", "keeps its facing while moving"),
   (
      "through",
      "through",
      "walks through everything and is walked through",
   ),
   ("on_top", "on top", "drawn above everything"),
];

const MOVEMENT_TIP: &str = "static: stands; look_around: turns now and then; wander: random steps in its range box; \
                            pace_*: walks to and fro within its range; approach: steps towards the player; custom: \
                            follows its move route. The reference games' types: turn, roam, rotate, patrol, circuit, \
                            mirror (copies the player), in_place, invisible";

const TRIGGER_TIP: &str = "action: the player faces it and presses A; player_touch: the player walks into it; \
                           event_touch: it walks into the player (or the player into it); autorun: runs again and \
                           again, the player waits; parallel: runs alongside play";

const KIND_TIP: &str = "A kind of the world's object kinds (a bush, a boulder): the battle structure's field actions on \
                        that kind are offered when the player faces it and it has no script";

/// The range of an object or a page; a cell each way when it has none.
pub(super) fn range_of(target: &Json) -> [i64; 2] {
   match target.entries("range") {
      [x, y] => [x, y].map(|part| part.as_integer().unwrap_or(1)),
      _ => [1, 1],
   }
}

/// The range with one of its sides changed.
pub(super) fn range_with(target: &Json, is_vertical: bool, cells: i64) -> Json {
   let mut range = range_of(target);
   range[usize::from(is_vertical)] = cells;
   Json::array(range)
}

/// Whether a movement option is on.
pub(super) fn option_of(target: &Json, option: &str, default: bool) -> bool {
   let options = target.get("options");
   let own = options.and_then(|options| options.get(option));
   own.map_or(default, |own| own.as_bool() == Some(true))
}

/// The check boxes of the movement options.
pub(super) fn option_checks(target: &Json, prefix: &str, is_enabled: bool) -> Element {
   let check = |((option, text, tip), (_, default)): ((&str, &str, &str), (&str, bool))| {
      let is_on = option_of(target, option, default);
      Element::check(format!("{prefix}{option}"), text, is_on)
         .with_tip(tip)
         .when(is_enabled)
   };
   let checks: Vec<Element> = OPTION_TEXTS.into_iter().zip(OPTIONS).map(check).collect();
   let rows = checks.chunks(OPTIONS_PER_ROW).enumerate();
   let rows =
      rows.map(|(row, checks)| Element::group(Kind::Row, format!("{prefix}row:{row}"), checks.to_vec()));
   Element::group(Kind::Column, format!("{prefix}rows"), rows.collect())
}

/// Names to choose from, with none before them.
pub(super) fn or_none(names: &[String]) -> impl Iterator<Item = String> {
   [String::new()].into_iter().chain(names.iter().cloned())
}

impl ObjectsPanel {
   /// Everything about the chosen object but its pages.
   pub(super) fn object_form(&self) -> Element {
      let title = "Chosen object";
      let Some((_, object)) = self.object() else {
         return Element::section("object_form", title, true, Vec::new());
      };
      let text = |key: &str| object.get(key).map(plain).unwrap_or_default();
      let movement = object.get("movement").map_or(STATIC.to_string(), plain);
      let settings = Settings::of(&movement, object.get("movement_args"));
      let mut fields: Vec<Element> = self.place_fields(&object);
      fields.push(
         choice_of("movement", "Movement", &movement, objects::movements())
            .with_tip(MOVEMENT_TIP)
            .prefixed(OBJECT_PREFIX),
      );
      let settings = settings.elements(&self.offered.vehicles);
      fields.extend(settings.into_iter().map(|setting| setting.prefixed(ARGS_PREFIX)));
      fields.extend(motion_fields(&object, objects::is_ranged(&movement)));
      fields.push(option_checks(&object, OPTION_PREFIX, true));
      let route = self.route.element(self.route_flags(), movement == CUSTOM);
      fields.push(route.prefixed(ROUTE_PREFIX));
      let spotter = object.get("spotter");
      let sight = spotter
         .and_then(|spotter| spotter.integer("sight"))
         .unwrap_or_default();
      let until = spotter
         .and_then(|spotter| spotter.get("until"))
         .map(plain)
         .unwrap_or_default();
      let trigger = object.get("trigger").map_or("action".to_string(), plain);
      let has_switches = object.get("self_switches").and_then(Json::as_bool) == Some(true);
      let flags = &self.offered.flags;
      let rest = [
         Element::line("script", "Script", text("script")).suggesting(or_none(&self.offered.scripts)),
         choice_of("trigger", "Trigger", &trigger, TRIGGERS).with_tip(TRIGGER_TIP),
         choice_of("kind", "Kind", &text("kind"), or_none(&self.offered.kinds)).with_tip(KIND_TIP),
         choice_of("flag", "Hidden while", &text("flag"), or_none(flags)).with_tip(
            "The object is hidden while this flag is set (a script sets it: items picked up, people who left)",
         ),
         Element::check("self_switches", "give it self switches A-D", has_switches)
            .with_tip("Objects whose pages or scripts use self switches get them anyway"),
         Element::number("sight", "Spotter sight", sight, 0, MAX_SIGHT)
            .lowest_as("not a spotter")
            .with_tip(
               "A spotter: when it faces the player within this many cells, it walks up and runs its script",
            ),
         choice_of("until", "Sight off once", &until, or_none(flags))
            .with_tip("Once this flag is set (by its script, say), the spotter no longer spots the player")
            .when(sight != 0),
      ];
      fields.extend(rest.into_iter().map(|field| field.prefixed(OBJECT_PREFIX)));
      Element::section("object_form", title, true, fields)
   }

   fn place_fields(&self, object: &Json) -> Vec<Element> {
      let text = |key: &str| object.get(key).map(plain).unwrap_or_default();
      let (x, y) = self.at;
      let facing = object.get("facing").map_or("down".to_string(), plain);
      let elevation = object.integer("elevation").unwrap_or_default();
      let fields = vec![
         Element::line("name", "Name", text("name")),
         Element::group(
            Kind::Row,
            "cell",
            vec![
               Element::number("x", "Cell x", x, MIN_CELL, MAX_CELL),
               Element::number("y", "y", y, MIN_CELL, MAX_CELL),
            ],
         ),
         Element::number("elevation", "Level", elevation, 0, MAX_ELEVATION).lowest_as("any level"),
         Element::line("sprite", "Sprite", text("sprite"))
            .suggesting(self.offered.sprites.iter().cloned())
            .with_tip("The sprite asset ('sprite:NAME'); one the game's assets lack is invisible in game"),
         choice_of("facing", "Facing", &facing, DIRECTIONS),
      ];
      fields
         .into_iter()
         .map(|field| field.prefixed(OBJECT_PREFIX))
         .collect()
   }
}

/// The range, and how fast and how often the object moves.
fn motion_fields(object: &Json, is_ranged: bool) -> [Element; 2] {
   let [range_x, range_y] = range_of(object);
   let speed = object.integer("speed").unwrap_or(DEFAULT_SPEED);
   let frequency = object.integer("frequency").unwrap_or(DEFAULT_FREQUENCY);
   let range = vec![
      Element::number("range_x", "Range x", range_x, 0, MAX_RANGE).when(is_ranged),
      Element::number("range_y", "y", range_y, 0, MAX_RANGE).when(is_ranged),
   ];
   let motion = vec![
      Element::number("speed", "Speed", speed, SPEEDS[0], SPEEDS[1]),
      Element::number(
         "frequency",
         "frequency",
         frequency,
         FREQUENCIES[0],
         FREQUENCIES[1],
      ),
   ];
   [("range", range), ("motion", motion)]
      .map(|(id, fields)| Element::group(Kind::Row, id, fields).prefixed(OBJECT_PREFIX))
}
