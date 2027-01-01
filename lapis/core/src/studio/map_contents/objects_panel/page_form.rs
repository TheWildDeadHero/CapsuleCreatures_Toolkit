//! The event pages of the chosen object: when each applies, and what it replaces.

use super::object_form::{option_checks, option_of, or_none, range_of, range_with};
use super::*;
use crate::compilers::event_compiler::{DIRECTIONS, MAX_VALUE, MIN_VALUE};
use crate::map_contents::objects::{FREQUENCIES, MAX_RANGE, SELF_SWITCHES, SPEEDS, TRIGGERS};
use crate::studio::worlds::choice_of;

/// The page leaves the object's own value.
const KEEP: &str = "(the object's)";

/// The value a variable is compared with at first.
const FIRST_VALUE: i64 = 1;

/// The self switches a page waits for; one alone may be stored as a text.
fn letters_of(page: &Json) -> Vec<String> {
   match page.get("when").and_then(|when| when.get("self")) {
      Some(Json::Text(letter)) => vec![letter.clone()],
      Some(Json::Array(letters)) => letters.iter().map(plain).collect(),
      _ => Vec::new(),
   }
}

impl ObjectsPanel {
   /// Changes fields of the chosen page.
   fn set_page(&mut self, fields: &[(&str, Option<Json>)]) {
      let (Some((index, _)), Some((place, page))) = (self.object(), self.chosen_page()) else {
         return;
      };

      if !fields
         .iter()
         .all(|(field, value)| page.get(field) == value.as_ref())
      {
         self.change("Change page", |map| {
            objects::set_page(map, index, place, None, fields)
         });
      }
   }

   /// Changes a condition of the chosen page.
   fn set_condition(&mut self, condition: &str, value: Option<Json>) {
      let (Some((index, _)), Some((place, page))) = (self.object(), self.chosen_page()) else {
         return;
      };
      let own = page.get("when").and_then(|when| when.get(condition));

      if own != value.as_ref() {
         self.change("Change page", |map| {
            objects::set_page(map, index, place, Some(&[(condition, value)]), &[])
         });
      }
   }

   /// Takes a condition of the chosen page.
   pub(super) fn condition_input(&mut self, condition: &str, input: &Input) {
      let text = input.text().unwrap_or_default();

      match condition {
         "value" => {
            if let Some(number) = input.number() {
               self.set_condition(condition, Some(number.into()));
            }
         }
         "equal" => self.set_condition(condition, input.flag().then_some(true.into())),
         _ => self.set_condition(condition, (!text.is_empty()).then(|| text.into())),
      }
   }

   /// Takes the check box of a self switch.
   pub(super) fn letter_input(&mut self, letter: &str, is_on: bool) {
      let Some((_, page)) = self.chosen_page() else {
         return;
      };
      let now = letters_of(&page);
      let is_ticked = |known: &&str| match *known == letter {
         true => is_on,
         false => now.iter().any(|own| own == known),
      };
      let ticked: Vec<&str> = SELF_SWITCHES.into_iter().filter(is_ticked).collect();

      if ticked != now {
         self.set_condition("self", (!ticked.is_empty()).then(|| Json::array(ticked)));
      }
   }

   /// Takes a field of the chosen page.
   pub(super) fn page_input(&mut self, field: &str, input: &Input) {
      let (Some((index, _)), Some((place, page))) = (self.object(), self.chosen_page()) else {
         return;
      };
      let text = input.text().unwrap_or_default().trim();
      let number = input.number();

      match field {
         "hidden" => self.set_page(&[(field, input.flag().then_some(true.into()))]),
         "speed" | "frequency" => {
            self.set_page(&[(field, number.filter(|number| *number != 0).map(Json::from))])
         }
         "has_range" => {
            let range = input.flag().then(|| Json::array(range_of(&page)));
            self.set_page(&[("range", range)]);
         }
         "range_x" | "range_y" => {
            if let Some(number) = number.filter(|_| page.has("range")) {
               let range = range_with(&page, field == "range_y", number);
               self.set_page(&[("range", Some(range))]);
            }
         }
         "has_options" => self.set_page(&[("options", input.flag().then(|| Json::object([])))]),
         "has_route" => {
            let is_on = input.flag();
            let has_route = page.get("route").is_some_and(|route| route.as_object().is_some());

            if has_route != is_on {
               let route = RouteChange {
                  steps: NEW_ROUTE.map(str::to_string).to_vec(),
                  repeats: None,
                  skips: None,
               };
               let label = if is_on { "Set route" } else { "Remove route" };
               self.change(label, |map| {
                  objects::set_route(map, index, Some(place), is_on.then_some(&route))
               });
            }
         }
         _ => {
            let own = (!text.is_empty() && text != KEEP).then(|| Json::from(text));
            self.set_page(&[(field, own)]);
         }
      }
   }

   /// Takes a movement option of the chosen page.
   pub(super) fn page_option_input(&mut self, option: &str, is_on: bool) {
      let Some((_, page)) = self.chosen_page().filter(|(_, page)| page.has("options")) else {
         return;
      };
      let mut options = Json::object([]);

      for (known, default) in OPTIONS {
         let is_ticked = match known == option {
            true => is_on,
            false => option_of(&page, known, default),
         };

         if is_ticked != default {
            options.set(known, is_ticked);
         }
      }

      self.set_page(&[("options", Some(options))]);
   }

   /// Adds a page that waits for the first flag (self switch A when there is none) and has the object's script, or its
   /// facing.
   pub(super) fn add_page(&mut self) {
      let Some((index, object)) = self.object() else {
         self.desk.explain("Add page", "object");
         return;
      };
      let condition = match self.offered.flags.first() {
         Some(flag) => ("flag", Some(Json::from(flag.as_str()))),
         None => ("self", Some("A".into())),
      };
      let field = match object.get("script") {
         Some(script) => ("script", Some(script.clone())),
         None => (
            "facing",
            Some(object.get("facing").cloned().unwrap_or("down".into())),
         ),
      };
      let added = self.change("Add page", |map| {
         objects::add_page(map, index, &[condition], &[field])
      });
      self.page = added.or(self.page);
   }

   /// Removes the chosen page.
   pub(super) fn remove_page(&mut self) {
      let (Some((index, _)), Some((place, _))) = (self.object(), self.chosen_page()) else {
         self.desk.explain("Remove page", "page");
         return;
      };

      if self
         .change("Remove page", |map| objects::remove_page(map, index, place))
         .is_some()
      {
         self.page = None;
      }
   }

   /// Moves the chosen page up or down.
   pub(super) fn move_page(&mut self, distance: i64) {
      let (Some((index, object)), Some((place, _))) = (self.object(), self.chosen_page()) else {
         self.desk.explain("Move page", "page");
         return;
      };
      let to = place + distance;

      if !(0..object.entries("pages").len() as i64).contains(&to) {
         return;
      }

      if self
         .change("Move page", |map| objects::move_page(map, index, place, to))
         .is_some()
      {
         self.page = usize::try_from(to).ok();
      }
   }

   // -- what is shown -------------------------------------------------------------------------------------------------

   /// The pages and the form of the chosen one.
   pub(super) fn page_section(&self) -> Element {
      let object = self.object();
      let pages = object
         .as_ref()
         .map(|(_, object)| object.entries("pages"))
         .unwrap_or_default();
      let row = |(place, page): (usize, &Json)| {
         let line = match page.as_object() {
            Some(_) => objects::describe_page(page),
            None => "?".to_string(),
         };
         Row::new(place.to_string(), [line])
      };
      let rows = pages.iter().enumerate().map(row).collect();
      let chosen = self.chosen_page();
      let place = chosen.as_ref().map(|(place, _)| place.to_string());
      let mut parts = vec![
         Element::rows("pages", place.unwrap_or_default(), rows),
         buttons(
            "page_buttons",
            [
               ("page_add", "Add", "A page waiting for a flag (or self switch A)"),
               ("page_remove", "Remove", ""),
               ("page_up", "Up", "Earlier pages lose to later ones"),
               ("page_down", "Down", ""),
            ],
         ),
      ];
      let none = Json::object([]);
      let page = chosen.as_ref().map_or(&none, |(_, page)| page);
      parts.extend(self.condition_fields(page, chosen.is_some()));
      let is_hidden = page.get("hidden").and_then(Json::as_bool) == Some(true);
      parts.extend(self.replaced_fields(page, chosen.is_some() && !is_hidden));
      Element::section(
         "page_form",
         "Pages (the last whose conditions all hold applies)",
         true,
         parts,
      )
   }

   fn condition_fields(&self, page: &Json, is_enabled: bool) -> [Element; 4] {
      let none = Json::object([]);
      let when = page.get("when").unwrap_or(&none);
      let text = |key: &str| when.get(key).map(plain).unwrap_or_default();
      let has_variable = when.has("var");
      let value = when.integer("value").unwrap_or(FIRST_VALUE);
      let is_equal = when.get("equal").and_then(Json::as_bool) == Some(true);
      let letters = letters_of(page);
      let letter = |letter: &str| {
         let is_on = letters.iter().any(|own| own == letter);
         Element::check(format!("{SELF_PREFIX}{letter}"), letter, is_on).when(is_enabled)
      };
      let mut switches = vec![Element::text("self_title", "While self")];
      switches.extend(SELF_SWITCHES.map(letter));
      let is_hidden = page.get("hidden").and_then(Json::as_bool) == Some(true);
      [
         choice_of("flag", "While flag", &text("flag"), or_none(&self.offered.flags))
            .when(is_enabled)
            .prefixed(WHEN_PREFIX),
         Element::group(
            Kind::Row,
            "variable",
            vec![
               choice_of(
                  "var",
                  "While variable",
                  &text("var"),
                  or_none(&self.offered.variables),
               )
               .when(is_enabled),
               Element::number("value", "", value, MIN_VALUE, MAX_VALUE).when(has_variable),
               Element::check("equal", "equal (else at least)", is_equal).when(has_variable),
            ],
         )
         .prefixed(WHEN_PREFIX),
         Element::group(Kind::Row, "self_row", switches),
         Element::check("hidden", "absent while this page applies", is_hidden)
            .when(is_enabled)
            .prefixed(PAGE_PREFIX),
      ]
   }

   fn replaced_fields(&self, page: &Json, is_enabled: bool) -> Vec<Element> {
      let text = |key: &str| page.get(key).map_or(KEEP.to_string(), plain);
      let choice = |id: &str, label: &str, options: Vec<String>| {
         let options = [KEEP.to_string()].into_iter().chain(options);
         choice_of(id, label, &text(id), options).when(is_enabled)
      };
      let texts = |options: &[&str]| -> Vec<String> { options.iter().map(|text| text.to_string()).collect() };
      let number = |id: &str, label: &str, range: [i64; 2]| {
         let number = page.integer(id).unwrap_or_default();
         Element::number(id, label, number, 0, range[1])
            .lowest_as(KEEP)
            .when(is_enabled)
      };
      let sprites = [KEEP.to_string()]
         .into_iter()
         .chain(self.offered.sprites.iter().cloned());
      let has_range = page.entries("range").len() == 2;
      let [range_x, range_y] = range_of(page);
      let own = |key: &str| page.get(key).is_some_and(|own| own.as_object().is_some());
      let (has_options, has_route) = (own("options"), own("route"));
      let ranges = vec![
         Element::check("has_range", "own range", has_range).when(is_enabled),
         Element::number("range_x", "x", range_x, 0, MAX_RANGE).when(is_enabled),
         Element::number("range_y", "y", range_y, 0, MAX_RANGE).when(is_enabled),
      ];
      let speeds = vec![
         number("speed", "Speed", SPEEDS),
         number("frequency", "frequency", FREQUENCIES),
      ];
      let first = [
         Element::line("sprite", "Sprite", text("sprite"))
            .suggesting(sprites)
            .when(is_enabled),
         choice("movement", "Movement", texts(&objects::movements())),
         Element::group(Kind::Row, "page_range", ranges),
         Element::group(Kind::Row, "page_motion", speeds),
         Element::check("has_options", "own options", has_options).when(is_enabled),
      ];
      let last = [
         choice("facing", "Facing", texts(&DIRECTIONS)),
         choice("script", "Script", self.offered.scripts.clone()),
         choice("trigger", "Trigger", texts(&TRIGGERS)),
      ];
      let route = self
         .page_route
         .element(self.route_flags(), is_enabled && has_route);
      let mut fields: Vec<Element> = first.map(|field| field.prefixed(PAGE_PREFIX)).to_vec();
      fields.push(option_checks(page, PAGE_OPTION_PREFIX, is_enabled && has_options));
      fields.push(
         Element::check("has_route", "own move route (movement custom)", has_route)
            .when(is_enabled)
            .prefixed(PAGE_PREFIX),
      );
      fields.push(route.prefixed(PAGE_ROUTE_PREFIX));
      fields.extend(last.map(|field| field.prefixed(PAGE_PREFIX)));
      fields
   }
}
