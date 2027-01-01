//! The fields of a condition's record as elements, and what the user's input makes of them.

use crate::battle::Kind as ListKind;
use crate::battle::structure::conditions::{ConditionKind, FieldForm, condition_fields};
use crate::battle::structure::name_lists::NameList;
use crate::compilers::battle::common::U8_MAX;
use crate::compilers::battle::conditions::{
   BOUND_TO, CLEARS_ON, COUNTS, DEFAULT_ESCALATION_CAP, DURATIONS, MAX_CHAIN_CAP, MAX_TURNS,
   MIN_CHAIN_DENOMINATOR,
};
use crate::json::{Json, plain};
use crate::studio::battle::parts::{name_checks, names_after};
use crate::studio::battle::{Desk, NONE_TEXT, choice_of, chosen, row};
use crate::studio::form::{Element, Input, Kind};

use super::FIELD_PREFIX;

/// The text of odds that always happen.
const ALWAYS: &str = "always";

/// What empty odds show.
const ODDS_HINT: &str = "n/m";
const SKIP_HINT: &str = "always or n/m";

/// The duration with a least and a most number of turns.
const RANGE: &str = "range";

/// The duration of a volatile status that gives none.
const USUAL_DURATION: &str = DURATIONS[1];

/// The least and the most turns of a new range.
const NEW_RANGE: (i64, i64) = (1, 1);

/// What the user reads about each field.
const HELP: [(&str, &str); 20] = [
   (
      "residual",
      "Share of max HP lost at the end of each turn (e.g. 1/8); empty: none",
   ),
   (
      "escalating",
      "The residual grows by one share each turn, up to the cap",
   ),
   (
      "skip",
      "Odds of losing the turn before a move (n/m); a volatile also takes 'always'",
   ),
   ("cure", "Odds of being cured before a move (n/m)"),
   (
      "turns",
      "Status: [min, max] turns it lasts (0 0: until cured). Others: the default duration (0: none)",
   ),
   ("immune_types", "Types it never affects"),
   ("thawed_by_move", "A move with this flag cures it"),
   ("thawed_by_hit", "A damaging hit of this type cures it"),
   ("cured_on_switch", "Switching out cures it"),
   ("color", "HUD colour index"),
   ("tags", "Tags it gives its holder (Flags & Tags)"),
   (
      "duration",
      "until_switch, one turn, or [min, max] turns (counted down; it ends at 0)",
   ),
   ("counts", "Where a [min, max] duration counts down"),
   ("counter", "A counter slot for its logic (holder.counter(X))"),
   ("word", "A word slot for its logic (holder.word(X))"),
   ("clears_on", "Events that end it"),
   (
      "passes",
      "Passed on when the holder switches out to pass its changes on",
   ),
   (
      "chain",
      "Consecutive uses succeed with odds 1 in den^n (n up to cap)",
   ),
   ("hud", "Start / end events reach the screen"),
   ("layers", "Most layers it stacks to"),
];

const BOUND_HELP: &str = "Bound to the battler that started it: it ends when that one leaves the field or faints (a \
                          hold, a bind, a link); a passing switch hands it on";

/// A field's name for the user.
pub fn field_label(key: &str) -> String {
   let mut words = key.replace('_', " ");

   if let Some(first) = words.get_mut(..1) {
      first.make_ascii_uppercase();
   }

   words
}

fn help(key: &str) -> &'static str {
   let known = HELP.iter().find(|(own, _)| *own == key);
   known.map_or(BOUND_HELP, |(_, text)| text)
}

/// What the names of a field can be.
fn offered(desk: &Desk, form: FieldForm) -> Vec<String> {
   let project = &desk.project;

   match form {
      FieldForm::Types | FieldForm::Type => project.names(ListKind::Types),
      FieldForm::Tags => project.listed_names(NameList::Tags),
      FieldForm::MoveFlag | FieldForm::Chain => project.listed_names(NameList::MoveFlags),
      FieldForm::Clears => CLEARS_ON.map(|(event, _)| event.to_string()).to_vec(),
      _ => BOUND_TO.map(str::to_string).to_vec(),
   }
}

/// The names ticked for a field.
fn ticked(form: FieldForm, value: Option<&Json>, names: &[String]) -> Vec<String> {
   match value.and_then(Json::as_array) {
      Some(given) => given.iter().map(plain).collect(),
      None if form == FieldForm::Clears => names.to_vec(),
      None => Vec::new(),
   }
}

fn spread(value: Option<&Json>, usual: (i64, i64)) -> (i64, i64) {
   let pair = value.and_then(Json::as_array).map(Vec::as_slice);
   let whole = |value: &Json, usual: i64| value.as_integer().unwrap_or(usual);

   match pair {
      Some([least, most]) => (whole(least, usual.0), whole(most, usual.1)),
      _ => usual,
   }
}

/// The word of a duration: one of the engine's, or that of a range.
fn duration_word(value: Option<&Json>) -> String {
   match value {
      Some(Json::Array(_)) => RANGE.to_string(),
      Some(value) if !value.is_null() => plain(value),
      _ => USUAL_DURATION.to_string(),
   }
}

fn part(value: Option<&Json>, key: &str, usual: i64) -> i64 {
   value
      .and_then(|value| value.get(key)?.as_integer())
      .unwrap_or(usual)
}

fn with_none(names: Vec<String>) -> impl Iterator<Item = String> {
   std::iter::once(NONE_TEXT.to_string()).chain(names)
}

/// The elements of a kind's fields.
pub fn record_fields(desk: &Desk, kind: ConditionKind, record: Option<&Json>) -> Vec<Element> {
   let element = |(key, form): &(&str, FieldForm)| {
      let value = record.and_then(|record| record.get(key));
      let is_counted = record.is_some_and(|record| record.list("duration").is_some());
      let element = field_element(desk, key, *form, value, is_counted);
      explained(element, help(key), record.is_some())
   };
   condition_fields(kind).iter().map(element).collect()
}

/// The element with help on what carries its label, usable or not.
fn explained(mut element: Element, tip: &str, is_usable: bool) -> Element {
   if element.kind == Kind::Row {
      if let Some(first) = element.children.first_mut() {
         first.tip = tip.to_string();
      }

      element
         .children
         .iter_mut()
         .for_each(|child| child.enabled &= is_usable);
      return element;
   }

   let is_enabled = element.enabled && is_usable;
   element.with_tip(tip).when(is_enabled)
}

fn field_element(desk: &Desk, key: &str, form: FieldForm, value: Option<&Json>, is_counted: bool) -> Element {
   let (id, label) = (format!("{FIELD_PREFIX}{key}"), field_label(key));
   let own = |part: &str| format!("{id}.{part}");
   let is_on = value.is_some_and(Json::is_true);
   let whole = |usual: i64| value.and_then(Json::as_integer).unwrap_or(usual);
   let text = || value.filter(|value| !value.is_null()).map(plain);

   match form {
      FieldForm::Flag => Element::check(id, label, is_on),
      FieldForm::Byte => Element::number(id, label, whole(0), 0, U8_MAX),
      FieldForm::Layers => Element::number(id, label, whole(1), 1, U8_MAX),
      FieldForm::Share | FieldForm::Odds | FieldForm::Skip => {
         let shown = if value == Some(&Json::Bool(true)) {
            ALWAYS.to_string()
         } else {
            text().unwrap_or_default()
         };
         let hint = if form == FieldForm::Skip {
            SKIP_HINT
         } else {
            ODDS_HINT
         };
         Element::line(id, label, shown).with_hint(hint)
      }
      FieldForm::Turns => {
         let (least, most) = spread(value, (0, 0));
         row(
            &id,
            vec![
               Element::number(own("lo"), label, least, 0, MAX_TURNS),
               Element::number(own("hi"), "to", most, 0, MAX_TURNS),
            ],
         )
      }
      FieldForm::Types | FieldForm::Tags | FieldForm::Clears => {
         let names = offered(desk, form);
         let ticked = ticked(form, value, &names);
         Element::section(own("box"), label, true, vec![name_checks(&id, &names, &ticked)])
      }
      FieldForm::Type | FieldForm::MoveFlag | FieldForm::Bound => {
         let shown = text().unwrap_or(NONE_TEXT.to_string());
         choice_of(&id, &label, &shown, with_none(offered(desk, form)))
      }
      FieldForm::Escalating => row(
         &id,
         vec![
            Element::check(own("on"), label, is_on),
            Element::number(
               own("cap"),
               "cap",
               part(value, "cap", DEFAULT_ESCALATION_CAP),
               1,
               U8_MAX,
            )
            .when(is_on),
         ],
      ),
      FieldForm::Duration => {
         let word = duration_word(value);
         let (least, most) = spread(value, NEW_RANGE);
         let words = DURATIONS.into_iter().chain([RANGE]);
         let turns = |part: &str, label: &str, value: i64| {
            Element::number(own(part), label, value, 0, U8_MAX).when(word == RANGE)
         };
         row(
            &id,
            vec![
               choice_of(&own("word"), &label, &word, words),
               turns("lo", "", least),
               turns("hi", "to", most),
            ],
         )
      }
      FieldForm::Counts => {
         let shown = text().unwrap_or(COUNTS[0].to_string());
         choice_of(&id, &label, &shown, COUNTS).when(is_counted)
      }
      FieldForm::Chain => {
         let kept_by = value.and_then(|chain| chain.text("kept_by"));
         let flags = with_none(offered(desk, form));
         let den = part(value, "den", MIN_CHAIN_DENOMINATOR);
         row(
            &id,
            vec![
               Element::check(own("on"), label, is_on),
               Element::number(own("den"), "1 in den^n, den", den, MIN_CHAIN_DENOMINATOR, U8_MAX).when(is_on),
               Element::number(own("cap"), "cap", part(value, "cap", 1), 1, MAX_CHAIN_CAP).when(is_on),
               choice_of(&own("kept_by"), "kept by", kept_by.unwrap_or(NONE_TEXT), flags).when(is_on),
            ],
         )
      }
   }
}

/// The value a field gets from the input of its element `id` ("KEY" or "KEY.PART"); nothing when it is no change of
/// a value.
pub fn field_value(
   desk: &Desk,
   form: FieldForm,
   now: Option<&Json>,
   id: &str,
   input: &Input,
) -> Option<Json> {
   let part_name = id.split_once('.').map_or("", |(_, part)| part);

   match form {
      FieldForm::Flag => {
         let is_same = input.flag() == now.is_some_and(Json::is_true);
         (!is_same).then(|| input.flag().into())
      }
      FieldForm::Byte | FieldForm::Layers => {
         let usual = i64::from(form == FieldForm::Layers);
         let is_same = now.is_none() && input.number() == Some(usual);
         input.number().filter(|_| !is_same).map(Json::from)
      }
      FieldForm::Share | FieldForm::Odds | FieldForm::Skip => Some(match input.text()?.trim() {
         "" => Json::Null,
         ALWAYS if form == FieldForm::Skip => true.into(),
         text => text.into(),
      }),
      FieldForm::Turns => changed_spread(now, (0, 0), part_name, input),
      FieldForm::Types | FieldForm::Tags | FieldForm::Clears => {
         let names = offered(desk, form);
         names_after(&names, &ticked(form, now, &names), input).map(Json::array)
      }
      FieldForm::Type | FieldForm::MoveFlag | FieldForm::Bound => Some(chosen(input.text()?).into()),
      FieldForm::Escalating if part_name == "on" => Some(input.flag().into()),
      FieldForm::Escalating => {
         let cap = input.number()?;
         let is_same = cap == part(now, "cap", DEFAULT_ESCALATION_CAP);
         (!is_same).then(|| Json::object([("cap", cap.into())]))
      }
      FieldForm::Duration if part_name == "word" => {
         let word = input.text()?;

         if word == duration_word(now) {
            return None;
         }

         Some(if word == RANGE {
            Json::array([NEW_RANGE.0, NEW_RANGE.1])
         } else {
            word.into()
         })
      }
      FieldForm::Duration => changed_spread(now, NEW_RANGE, part_name, input),
      FieldForm::Counts => {
         let place = input.text()?;
         let is_usual = now.is_none() && place == COUNTS[0];
         (!is_usual).then(|| place.into())
      }
      FieldForm::Chain => {
         if part_name == "on" && !input.flag() {
            return Some(Json::Null);
         }

         let mut chain = Json::object([
            ("den", part(now, "den", MIN_CHAIN_DENOMINATOR).into()),
            ("cap", part(now, "cap", 1).into()),
         ]);
         let kept_by = match part_name {
            "kept_by" => chosen(input.text()?),
            _ => now.and_then(|chain| chain.text("kept_by")),
         };

         if let ("den" | "cap", Some(number)) = (part_name, input.number()) {
            chain.set(part_name, number);
         }

         if let Some(flag) = kept_by {
            chain.set("kept_by", flag);
         }

         Some(chain)
      }
   }
}

/// A least and a most number after one of them changed.
fn changed_spread(now: Option<&Json>, usual: (i64, i64), part_name: &str, input: &Input) -> Option<Json> {
   let (least, most) = spread(now, usual);
   let number = input.number()?;
   let changed = match part_name {
      "lo" => (number, most),
      _ => (least, number),
   };
   (changed != (least, most)).then(|| Json::array([changed.0, changed.1]))
}
