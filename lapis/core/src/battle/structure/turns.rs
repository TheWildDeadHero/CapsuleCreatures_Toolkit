//! The structure of a turn: who acts first, the order effects run in, and what the end of a turn does.

use super::policies::BATTLE_PLACE;
use super::{moved_place, place_in, set_or_remove};
use crate::battle::project::BattleProject;
use crate::compilers::battle::turn::{
   AT_MOST_ONCE_PHASES, BRACKET_MAX, BRACKET_MIN, EACH_PHASES, END_PHASES, MAX_END_PHASES, MOVE_PRIORITY,
   ONCE_PHASES, PHASE_EACH, SEND_ORDERS, SOURCES, SWITCH_IN_ORDERS, TIE_RULES, compile_turn, default_turn,
};
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// The structure's key of the turn.
pub const TURN_KEY: &str = "turn";

/// The key of the action brackets.
pub const BRACKETS_KEY: &str = "brackets";

/// The key of the rule for equal speeds.
pub const TIE_KEY: &str = "tie";

/// The key of the phases at the end of a turn.
pub const END_KEY: &str = "end_of_turn";

/// The key of the order effects run in.
pub const ORDER_KEY: &str = "effect_order";

/// The key of how a battle starts.
pub const SWITCHING_KEY: &str = "switching";

/// The parts that can be left to the engine again, the whole turn last.
pub const TURN_PARTS: [&str; 6] = [BRACKETS_KEY, TIE_KEY, END_KEY, ORDER_KEY, SWITCHING_KEY, TURN_KEY];

/// The bracket that can be each move's own priority.
pub const MOVE_BRACKET: &str = "move";

/// The phase that lists sources of effects.
pub const BATTLERS_PHASE: &str = "battlers";

/// The settings that are one of some words, by their full names.
pub const TURN_CHOICES: [(&str, &[&str]); 3] = [
   (TIE_KEY, &TIE_RULES),
   ("switching.send_out", &SEND_ORDERS),
   ("switching.switch_in", &SWITCH_IN_ORDERS),
];

const RUN_KEY: &str = "run";
const SOURCES_KEY: &str = "sources";
const EACH_KEY: &str = "each";

/// What each phase does.
const PHASE_NOTES: [(&str, &str); END_PHASES.len()] = [
   ("weather", "the weather's residual and countdown"),
   (
      BATTLERS_PHASE,
      "each active battler's residual hooks, by source (its statuses, volatiles, ...)",
   ),
   ("sides", "each side condition's residual and countdown"),
   ("field", "each field condition's residual and countdown"),
   ("regen", "the resources' end-of-turn amounts"),
   (
      "delayed",
      "the pending effects of `delay` count down; one that is due lands (its move's land phase runs); needed when the \
       logic uses delay",
   ),
];

/// What a phase does, and how often a turn has it.
pub fn phase_note(run: &str) -> String {
   let note = PHASE_NOTES.iter().find(|(own, _)| *own == run);
   let note = note.map_or("an end-of-turn phase of the engine", |(_, note)| *note);
   let times = match run {
      run if ONCE_PHASES.contains(&run) => " (exactly once)",
      run if AT_MOST_ONCE_PHASES.contains(&run) => " (at most once)",
      BATTLERS_PHASE => " (at least once)",
      _ => "",
   };
   format!("{note}{times}")
}

/// The names of the action brackets.
pub fn bracket_names() -> Vec<String> {
   let turn = default_turn();
   let brackets = turn.get(BRACKETS_KEY).and_then(Json::as_object);
   brackets
      .into_iter()
      .flatten()
      .map(|(name, _)| name.clone())
      .collect()
}

/// The turn as the engine takes it: what the structure says over the engine's own.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnValue {
   /// Every part.
   pub value: Json,
   /// The settings the structure leaves to the engine, as "tie" or "brackets.run".
   pub defaults: Vec<String>,
}

impl TurnValue {
   /// Whether a setting is the engine's.
   pub fn is_default(&self, key: &str) -> bool {
      self.defaults.iter().any(|own| own == key)
   }

   /// A setting by its full name.
   pub fn setting(&self, key: &str) -> String {
      let part = key
         .split('.')
         .try_fold(&self.value, |value, part| value.get(part));
      part.map(plain).unwrap_or_default()
   }

   /// The order effects run in.
   pub fn effect_order(&self) -> Vec<String> {
      self.value.entries(ORDER_KEY).iter().map(plain).collect()
   }

   fn mark(&self, key: &str) -> &'static str {
      if self.is_default(key) { " (default)" } else { "" }
   }

   /// The settings of a part as text.
   fn part_text(&self, part: &str) -> String {
      let settings = self.value.get(part).and_then(Json::as_object);
      let setting = |(key, value): (&String, &Json)| {
         format!("{key} {}{}", plain(value), self.mark(&format!("{part}.{key}")))
      };
      settings
         .into_iter()
         .flatten()
         .map(setting)
         .collect::<Vec<_>>()
         .join(", ")
   }
}

/// A phase at the end of a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseRow {
   /// What runs.
   pub run: String,
   /// The sources of effects a phase of the battlers states itself.
   pub sources: Option<Vec<String>>,
   /// The sources that run, in order.
   pub runs: Vec<String>,
   /// For whom a phase of the sides or the field runs.
   pub each: Option<String>,
}

impl PhaseRow {
   /// The phase in words, with its place.
   pub fn text(&self, index: usize) -> String {
      let more = match &self.each {
         _ if self.run == BATTLERS_PHASE => {
            let from = if self.sources.is_some() {
               ""
            } else {
               " (the effect order)"
            };
            format!(": {}{from}", self.runs.join(", "))
         }
         Some(each) => format!(": each {each}"),
         None => String::new(),
      };
      format!("{index} {}{more}", self.run)
   }
}

/// Whether some sources are every source once.
fn is_every_source(order: &[String]) -> bool {
   let mut given: Vec<&str> = order.iter().map(String::as_str).collect();
   let mut all = SOURCES.to_vec();
   given.sort_unstable();
   all.sort_unstable();
   given == all
}

impl BattleProject {
   /// The turn the engine takes.
   pub fn turn(&self) -> TurnValue {
      let given = self.value(TURN_KEY);
      let given = given.as_deref();
      let mut value = default_turn();
      let mut defaults = Vec::new();

      for (key, own) in value.as_object_mut().into_iter().flatten() {
         let stated = given.and_then(|given| given.get(key));

         match (own.as_object_mut(), stated) {
            (None, None) => defaults.push(key.clone()),
            (Some(parts), stated) if stated.is_none_or(|stated| stated.as_object().is_some()) => {
               for (part, own) in parts.iter_mut() {
                  match stated.and_then(|stated| stated.get(part)) {
                     Some(stated) => *own = stated.clone(),
                     None => defaults.push(format!("{key}.{part}")),
                  }
               }
            }
            (_, Some(stated)) => *own = stated.clone(),
            _ => {}
         }
      }

      TurnValue { value, defaults }
   }

   /// Compiles the turn on its own.
   pub fn check_turn(&self) -> Outcome<()> {
      let source = self.value(TURN_KEY).map(|source| source.clone());
      compile_turn(source.as_ref(), BATTLE_PLACE).map(|_| ())
   }

   /// Changes the turn; refused when it compiled before and does not after.
   fn change_turn<T>(&self, change: impl FnOnce(&mut Json) -> T) -> Outcome<T> {
      let was_fine = self.check_turn().is_ok();
      let result = self.amend(TURN_KEY, |data| change(data.object_or_new(TURN_KEY)));

      if was_fine {
         self.check_turn()?;
      }

      Ok(result)
   }

   /// Sets who acts first: a number, "priority" for moves, or nothing for the engine's own.
   pub fn set_bracket(&self, name: &str, value: Option<&Json>) -> Outcome<()> {
      let names = bracket_names();

      if !names.iter().any(|own| own == name) {
         refuse!("no bracket {} (brackets: {})", repr_text(name), names.join(", "));
      }

      let is_move = name == MOVE_BRACKET;
      let is_fine = |value: &Json| {
         let number = value.as_integer();
         let is_word = is_move && value.as_text() == Some(MOVE_PRIORITY);
         is_word || number.is_some_and(|number| (BRACKET_MIN..=BRACKET_MAX).contains(&number))
      };

      if let Some(value) = value.filter(|value| !is_fine(value)) {
         let word = if is_move {
            format!(" or {}", repr_text(MOVE_PRIORITY))
         } else {
            String::new()
         };
         refuse!(
            "bracket {name}: {BRACKET_MIN} to {BRACKET_MAX}{word}, got {}",
            repr(value)
         );
      }

      self.change_turn(|turn| set_or_remove(turn.object_or_new(BRACKETS_KEY), name, value.cloned()))
   }

   /// Sets one of [`TURN_CHOICES`]; nothing for the engine's own.
   pub fn set_turn_choice(&self, key: &str, value: Option<&str>) -> Outcome<()> {
      let Some((_, words)) = TURN_CHOICES.iter().find(|(own, _)| *own == key) else {
         let known = TURN_CHOICES.map(|(own, _)| own).join(", ");
         refuse!("no turn setting {} ({known})", repr_text(key));
      };

      if let Some(value) = value.filter(|value| !words.contains(value)) {
         refuse!("{key}: one of {}, got {}", words.join(", "), repr_text(value));
      }

      self.change_turn(|turn| {
         let (holder, key) = match key.split_once('.') {
            Some((part, key)) => (turn.object_or_new(part), key),
            None => (turn, key),
         };
         set_or_remove(holder, key, value.map(Json::from));
      })
   }

   /// Sets the order effects run in: every source once, or nothing for the engine's own.
   pub fn set_effect_order(&self, order: Option<&[String]>) -> Outcome<()> {
      if order.is_some_and(|order| !is_every_source(order)) {
         refuse!("effect_order lists every source once ({})", SOURCES.join(", "));
      }

      let order = order.map(|order| Json::array(order.iter().map(String::as_str)));
      self.change_turn(|turn| set_or_remove(turn, ORDER_KEY, order))
   }

   /// Lets the effects of a source run earlier or later. Tells whether there was room.
   pub fn move_effect_source(&self, name: &str, distance: isize) -> Outcome<bool> {
      let mut order = self.turn().effect_order();
      let Some(from) = order.iter().position(|own| own == name) else {
         refuse!("no source {} ({})", repr_text(name), order.join(", "));
      };
      let Some(to) = moved_place(from, distance, order.len()) else {
         return Ok(false);
      };
      let source = order.remove(from);
      order.insert(to, source);
      self.set_effect_order(Some(&order))?;
      Ok(true)
   }

   // -- the end of a turn ---------------------------------------------------------------------------------------------

   /// The phases at the end of a turn.
   pub fn turn_phases(&self) -> Vec<PhaseRow> {
      let turn = self.turn();
      let order = turn.effect_order();
      let row = |phase: &Json| {
         let run = phase.get(RUN_KEY).map_or("None".to_string(), plain);
         let sources: Option<Vec<String>> =
            phase.list(SOURCES_KEY).map(|own| own.iter().map(plain).collect());
         let runs = sources.clone().unwrap_or(order.clone());
         let is_each = EACH_PHASES.contains(&run.as_str());
         let each = phase.get(EACH_KEY).map_or(PHASE_EACH[0].to_string(), plain);
         PhaseRow {
            runs: if run == BATTLERS_PHASE { runs } else { Vec::new() },
            each: is_each.then_some(each),
            sources,
            run,
         }
      };
      turn.value.entries(END_KEY).iter().map(row).collect()
   }

   /// Changes the phases; the engine's own are written out first when the structure states none.
   fn change_phases<T>(&self, change: impl FnOnce(&mut Vec<Json>) -> T) -> Outcome<T> {
      let phases = self.turn().value.entries(END_KEY).to_vec();
      self.change_turn(|turn| {
         if turn.list(END_KEY).is_none() {
            turn.set(END_KEY, Json::Array(phases));
         }

         change(turn.list_or_new(END_KEY))
      })
   }

   fn phase_place(&self, index: i64) -> Outcome<(usize, Json)> {
      let turn = self.turn();
      let phases = turn.value.entries(END_KEY);
      let at = usize::try_from(index).ok();
      let phase = at.and_then(|at| Some((at, phases.get(at)?)));

      match phase.filter(|(_, phase)| phase.as_object().is_some()) {
         Some((at, phase)) => Ok((at, phase.clone())),
         None => refuse!("no end-of-turn phase {index} (0-{})", phases.len() as i64 - 1),
      }
   }

   /// Adds a phase, at a place or at the end. Gives its place.
   pub fn add_phase(&self, run: &str, index: Option<i64>) -> Outcome<usize> {
      if !END_PHASES.contains(&run) {
         refuse!("no phase {} ({})", repr_text(run), END_PHASES.join(", "));
      }

      let count = self.turn_phases().len();

      if count >= MAX_END_PHASES {
         refuse!("at most {MAX_END_PHASES} end-of-turn phases (the engine's limit)");
      }

      let at = place_in(count, index);
      self.change_phases(|phases| phases.insert(at, Json::object([(RUN_KEY, run.into())])))?;
      Ok(at)
   }

   /// Removes a phase the engine does not need.
   pub fn remove_phase(&self, index: i64) -> Outcome<()> {
      let (at, _) = self.phase_place(index)?;
      self.change_phases(|phases| {
         phases.remove(at);
      })
   }

   /// Moves a phase to another place. Tells whether it moved.
   pub fn move_phase_to(&self, index: i64, to: usize) -> Outcome<bool> {
      let (at, _) = self.phase_place(index)?;
      let is_moved = to != at && to < self.turn_phases().len();
      self.change_phases(|phases| {
         if is_moved {
            let phase = phases.remove(at);
            phases.insert(to, phase);
         }

         is_moved
      })
   }

   /// Lets a phase run earlier or later. Tells whether there was room.
   pub fn move_phase(&self, index: i64, distance: isize) -> Outcome<bool> {
      let (at, _) = self.phase_place(index)?;
      let to = moved_place(at, distance, self.turn_phases().len());
      self.move_phase_to(index, to.unwrap_or(at))
   }

   /// Sets the sources of effects a phase of the battlers runs; nothing for the effect order.
   pub fn set_phase_sources(&self, index: i64, names: Option<&[String]>) -> Outcome<()> {
      let (at, phase) = self.phase_place(index)?;

      if phase.text(RUN_KEY) != Some(BATTLERS_PHASE) {
         refuse!("only a {BATTLERS_PHASE} phase lists sources");
      }

      if let Some(names) = names {
         let is_fine =
            |(at, name): (usize, &String)| SOURCES.contains(&name.as_str()) && !names[..at].contains(name);

         if names.is_empty() || !names.iter().enumerate().all(is_fine) {
            refuse!(
               "sources: a non-empty list of distinct sources ({})",
               SOURCES.join(", ")
            );
         }
      }

      let names = names.map(|names| Json::array(names.iter().map(String::as_str)));
      self.change_phases(|phases| set_or_remove(&mut phases[at], SOURCES_KEY, names))
   }

   /// Sets for whom a phase of the sides or the field runs; nothing for the engine's own.
   pub fn set_phase_each(&self, index: i64, each: Option<&str>) -> Outcome<()> {
      let (at, phase) = self.phase_place(index)?;
      let runs_each = phase.text(RUN_KEY).is_some_and(|run| EACH_PHASES.contains(&run));

      if !runs_each {
         refuse!(
            "only a {} phase says for whom its residual runs",
            EACH_PHASES.join(" or ")
         );
      }

      if let Some(each) = each.filter(|each| !PHASE_EACH.contains(each)) {
         refuse!("each: one of {}, got {}", PHASE_EACH.join(", "), repr_text(each));
      }

      self.change_phases(|phases| set_or_remove(&mut phases[at], EACH_KEY, each.map(Json::from)))
   }

   /// Leaves one of [`TURN_PARTS`] to the engine. Tells whether the structure had it.
   pub fn reset_turn(&self, part: &str) -> Outcome<bool> {
      if part == TURN_KEY {
         let removed = self.amend(TURN_KEY, |data| data.remove(TURN_KEY));
         return Ok(removed.is_some_and(|removed| !removed.is_null()));
      }

      let parts = &TURN_PARTS[..TURN_PARTS.len() - 1];

      if !parts.contains(&part) {
         refuse!("no turn part {} ({})", repr_text(part), parts.join(", "));
      }

      if self.value(TURN_KEY).is_none_or(|turn| !turn.has(part)) {
         return Ok(false);
      }

      self.change_turn(|turn| turn.remove(part))?;
      Ok(true)
   }

   /// The turn as text; "(default)" marks what is the engine's.
   pub fn turn_lines(&self) -> Vec<String> {
      let turn = self.turn();
      let mut lines = vec![
         format!("brackets: {}", turn.part_text(BRACKETS_KEY)),
         format!("tie: {}{}", turn.setting(TIE_KEY), turn.mark(TIE_KEY)),
         format!(
            "effect_order: {}{}",
            turn.effect_order().join(", "),
            turn.mark(ORDER_KEY)
         ),
         format!("switching: {}", turn.part_text(SWITCHING_KEY)),
         format!("end_of_turn{}:", turn.mark(END_KEY)),
      ];
      let phases = self.turn_phases();
      lines.extend(
         phases
            .iter()
            .enumerate()
            .map(|(at, phase)| format!("  {}", phase.text(at))),
      );
      let notes = END_PHASES.map(|run| format!("{run}: {}", phase_note(run)));
      lines.push(format!("phases: {}", notes.join("; ")));
      lines.extend(
         self
            .check_turn()
            .err()
            .map(|problem| format!("error: {}", problem.message())),
      );
      lines
   }
}
