//! The panel of the turn: who acts first, the order effects run in, and what the end of a turn does.

use std::rc::Rc;

use crate::battle::structure::turns::{
   BATTLERS_PHASE, BRACKETS_KEY, END_KEY, MOVE_BRACKET, ORDER_KEY, PhaseRow, TURN_CHOICES, TurnValue,
   bracket_names, phase_note,
};
use crate::compilers::battle::turn::{BRACKET_MAX, BRACKET_MIN, END_PHASES, MOVE_PRIORITY, PHASE_EACH};
use crate::json::Json;
use crate::studio::battle::parts::{name_checks, names_after};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, place_beside, row};
use crate::studio::form::{Element, Input, Kind, Row, Side, Tone};

const NOTE: &str = "The turn: who acts first (brackets, then speed, then the tie rule), the order hooks are dispatched \
                    in, and what the end of each turn runs. Grey: the engine's default (the manifest \
                    leaves it out).";

/// What a control shows whose value is the engine's.
const DEFAULT_TIP: &str = "engine default (the manifest leaves it out)";

/// The titles of the settings of [`TURN_CHOICES`].
const CHOICE_TITLES: [&str; TURN_CHOICES.len()] = ["Speed tie", "Send out", "Switch-in hooks"];

/// What the elements of several things begin with: a bracket, a setting, a part to give back.
const BRACKET: &str = "bracket";
const SETTING: &str = "setting";
const RESET: &str = "reset";

const MOVE_PRIORITY_BOX: &str = "move_priority";
const ORDER: &str = "order";
const PHASES: &str = "phases";
const SOURCES: &str = "sources";
const USE_ORDER: &str = "use_order";
const EACH: &str = "each";
const NEW_PHASE: &str = "phase.kind";
const EGGS: &str = "allow_eggs";

/// The section of the structure that says whether eggs battle.
const RULES_SECTION: &str = "rules";

/// The panel.
pub struct TurnPanel {
   desk: Desk,
   /// The chosen source of the effect order.
   source: Option<String>,
   /// The chosen phase of the end of the turn.
   phase: usize,
   /// The kind of the phase to add.
   kind: String,
}

/// A control, grayed when the engine gives its value.
pub(super) fn marked(element: Element, is_default: bool) -> Element {
   if is_default {
      element.by_default(true).with_tip(DEFAULT_TIP)
   } else {
      element
   }
}

fn toned(row: Row, is_default: bool) -> Row {
   if is_default {
      row.toned(Tone::Faint).with_tip(DEFAULT_TIP)
   } else {
      row
   }
}

impl TurnPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         source: None,
         phase: 0,
         kind: END_PHASES[0].to_string(),
      }
   }

   fn brackets(&self, turn: &TurnValue) -> Element {
      let brackets = turn.value.get(BRACKETS_KEY);
      let mut elements = Vec::new();

      for name in bracket_names() {
         let value = brackets.and_then(|own| own.get(&name));
         let is_priority = name == MOVE_BRACKET && value.and_then(Json::as_text) == Some(MOVE_PRIORITY);
         let number = Element::number(
            format!("{BRACKET}.{name}"),
            &name,
            value.and_then(Json::as_integer).unwrap_or_default(),
            BRACKET_MIN,
            BRACKET_MAX,
         )
         .when(!is_priority);
         let number = marked(number, turn.is_default(&format!("{BRACKETS_KEY}.{name}")));

         if name == MOVE_BRACKET {
            let priority = Element::check(MOVE_PRIORITY_BOX, "each move's priority", is_priority);
            elements.push(row("bracket.moves", vec![number, priority]));
         } else {
            elements.push(number);
         }
      }

      elements.push(reset_button(BRACKETS_KEY, "The engine's brackets"));
      Element::section("brackets", "Action brackets (bigger acts first)", true, elements)
   }

   fn order(&self, turn: &TurnValue) -> Element {
      let mut elements: Vec<Element> = TURN_CHOICES
         .into_iter()
         .zip(CHOICE_TITLES)
         .map(|((key, words), title)| {
            let id = format!("{SETTING}.{key}");
            let choice = choice_of(&id, title, &turn.setting(key), words.iter().copied());
            marked(choice, turn.is_default(key))
         })
         .collect();
      let is_default = turn.is_default(ORDER_KEY);
      let sources = turn.effect_order().into_iter();
      let sources = sources.map(|name| toned(Row::new(&name, [&name]), is_default));
      let has_source = self.source.is_some();
      let takes_eggs = self.desk.project.section_takes_eggs(RULES_SECTION);
      elements.extend([
         Element::text("order.title", "Effect order"),
         Element::rows(
            ORDER,
            self.source.as_deref().unwrap_or_default(),
            sources.collect(),
         )
         .dropping_between()
         .growing(),
         row(
            "order.buttons",
            vec![
               Element::button("order.up", "Up", "Earlier in the dispatch order").when(has_source),
               Element::button("order.down", "Down", "Later in the dispatch order").when(has_source),
               reset_button(ORDER_KEY, "The engine's order"),
            ],
         ),
         Element::check(EGGS, "Eggs may battle", takes_eggs)
            .with_tip("Battle setup sends no egg in unless this is on (rules.allow_eggs)"),
      ]);
      Element::section("order.part", "Order", true, elements).growing()
   }

   fn phases(&self, turn: &TurnValue) -> Element {
      let phases = self.desk.project.turn_phases();
      let is_default = turn.is_default(END_KEY);
      let shown = |(index, phase): (usize, &PhaseRow)| {
         let more = match &phase.each {
            _ if phase.run == BATTLERS_PHASE => format!(": {}", phase.runs.join(", ")),
            Some(each) => format!(": each {each}"),
            None => String::new(),
         };
         let line = Row::new(index.to_string(), [format!("{index} {}{more}", phase.run)]);
         toned(line, is_default)
      };
      let rows = phases.iter().enumerate().map(shown).collect();
      let chosen = phases.get(self.phase);
      let has_phase = chosen.is_some();
      let note = chosen.map(|phase| format!("{}: {}", phase.run, phase_note(&phase.run)));
      let mut elements = vec![
         Element::rows(PHASES, self.phase.to_string(), rows)
            .dropping_between()
            .growing(),
         Element::note("phase.note", note.unwrap_or_default()),
         row(
            "phase.buttons",
            vec![
               choice_of(NEW_PHASE, "", &self.kind, END_PHASES).with_tip(phase_note(&self.kind)),
               Element::button("phase.add", "Add", "Add after the selected"),
               Element::button("phase.remove", "Remove", "Remove the selected phase").when(has_phase),
               Element::button("phase.up", "Up", "").when(has_phase),
               Element::button("phase.down", "Down", "").when(has_phase),
            ],
         ),
      ];

      if let Some(phase) = chosen.filter(|phase| phase.run == BATTLERS_PHASE) {
         let own = phase.sources.is_some();
         let names = offered(phase, &turn.effect_order());
         elements.extend([
            Element::check(USE_ORDER, "Sources: the effect order", !own),
            name_checks(SOURCES, &names, &phase.runs).when(own),
         ]);
      }

      let each = chosen.and_then(|phase| phase.each.as_deref());
      elements.extend([
         choice_of(EACH, "Residual for", each.unwrap_or_default(), PHASE_EACH).when(each.is_some()),
         reset_button(END_KEY, "The engine's phases"),
      ]);
      Element::section("end", "End of turn, in order", true, elements).growing()
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn set_bracket(&mut self, name: &str, value: Json) {
      self
         .desk
         .edit("Turn bracket", |project| project.set_bracket(name, Some(&value)));
   }

   fn set_move_priority(&mut self, is_priority: bool) {
      // A bracket of its own starts at what the number shows while each move has its priority.
      let value = if is_priority {
         MOVE_PRIORITY.into()
      } else {
         0.into()
      };
      self.set_bracket(MOVE_BRACKET, value);
   }

   fn move_source(&mut self, distance: isize) {
      if let Some(name) = self.source.clone() {
         self.desk.edit("Effect order", |project| {
            project.move_effect_source(&name, distance)
         });
      }
   }

   /// Puts a source above or below another one.
   fn drop_source(&mut self, name: &str, other: &str, side: Side) {
      let mut order = self.desk.project.turn().effect_order();
      let place = |wanted: &str| order.iter().position(|own| own == wanted);

      if let (Some(from), Some(to)) = (place(name), place(other))
         && let Some(to) = place_beside(from, to, side)
      {
         let moved = order.remove(from);
         order.insert(to, moved);
         self.source = Some(name.to_string());
         self
            .desk
            .edit("Effect order", |project| project.set_effect_order(Some(&order)));
      }
   }

   fn phase_input(&mut self, part: &str, input: &Input) {
      let at = self.phase as i64;
      let count = self.desk.project.turn_phases().len();

      match part {
         "kind" => self.kind = input.text().unwrap_or_default().to_string(),
         "add" => {
            let (kind, place) = (self.kind.clone(), (count > 0).then_some(at + 1));
            self
               .desk
               .edit("Add phase", |project| project.add_phase(&kind, place));
         }
         "remove" => {
            self.desk.edit("Remove phase", |project| project.remove_phase(at));
         }
         _ => {
            let distance = if part == "up" { -1 } else { 1 };
            let moved = self
               .desk
               .edit("Move phase", |project| project.move_phase(at, distance));

            if moved.is_some() {
               self.phase = self
                  .phase
                  .saturating_add_signed(distance)
                  .min(count.saturating_sub(1));
            }
         }
      }
   }

   fn drop_phase(&mut self, from: &str, other: &str, side: Side) {
      if let (Ok(from), Ok(to)) = (from.parse::<usize>(), other.parse::<usize>())
         && let Some(to) = place_beside(from, to, side)
      {
         let moved = self
            .desk
            .edit("Move phase", |project| project.move_phase_to(from as i64, to));

         if moved.is_some() {
            self.phase = to;
         }
      }
   }

   fn set_sources(&mut self, names: Option<Vec<String>>) {
      let at = self.phase as i64;
      self.desk.edit("Phase sources", |project| {
         project.set_phase_sources(at, names.as_deref())
      });
   }

   fn source_input(&mut self, id: &str, input: &Input) {
      let phases = self.desk.project.turn_phases();
      let Some(phase) = phases.get(self.phase) else {
         return;
      };

      if id == USE_ORDER {
         // Sources of its own start as the ones it runs now.
         let own = (!input.flag()).then(|| phase.runs.clone());
         return self.set_sources(own);
      }

      let order = self.desk.project.turn().effect_order();

      if let Some(names) = names_after(&offered(phase, &order), &phase.runs, input) {
         self.set_sources(Some(names));
      }
   }
}

/// The sources offered for a phase: those it runs, then the other ones.
fn offered(phase: &PhaseRow, order: &[String]) -> Vec<String> {
   let others = order.iter().filter(|name| !phase.runs.contains(name));
   phase.runs.iter().chain(others).cloned().collect()
}

fn reset_button(part: &str, tip: &str) -> Element {
   Element::button(format!("{RESET}.{part}"), "Engine default", tip)
}

impl Panel for TurnPanel {
   fn id(&self) -> &'static str {
      "turn"
   }

   fn title(&self) -> String {
      "Turn".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let phases = self.desk.project.turn_phases().len();
      self.phase = self.phase.min(phases.saturating_sub(1));
   }

   fn form(&self) -> Element {
      let turn = self.desk.project.turn();
      let parts = vec![
         column("turn.brackets", vec![self.brackets(&turn)]).growing(),
         column("turn.order", vec![self.order(&turn)]).growing(),
         column("turn.end", vec![self.phases(&turn)]).growing(),
      ];
      column(
         "turn",
         vec![
            Element::note("note", NOTE),
            Element::group(Kind::Split, "parts", parts).growing(),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         (ORDER, Input::Value(name)) => self.source = Some(name.clone()).filter(|name| !name.is_empty()),
         (ORDER, Input::DropBeside(name, other, side)) => self.drop_source(name, other, *side),
         ("order.up", _) => self.move_source(-1),
         ("order.down", _) => self.move_source(1),
         (PHASES, Input::Value(index)) => self.phase = index.parse().unwrap_or(self.phase),
         (PHASES, Input::DropBeside(from, other, side)) => self.drop_phase(from, other, *side),
         (MOVE_PRIORITY_BOX, _) => self.set_move_priority(input.flag()),
         (USE_ORDER | SOURCES, _) => self.source_input(id, &input),
         (EACH, Input::Value(each)) => {
            let at = self.phase as i64;
            self
               .desk
               .edit("Phase each", |project| project.set_phase_each(at, Some(each)));
         }
         (EGGS, _) => {
            let takes_eggs = input.flag();
            self.desk.edit("Eggs may battle", |project| {
               project.set_egg_refusal(RULES_SECTION, "", takes_eggs)
            });
         }
         _ => match id.split_once('.') {
            Some((BRACKET, name)) => {
               if let Some(value) = input.number() {
                  self.set_bracket(name, value.into());
               }
            }
            Some((SETTING, key)) => {
               self.desk.edit(&format!("Turn {key}"), |project| {
                  project.set_turn_choice(key, input.text())
               });
            }
            Some((RESET, part)) => {
               self
                  .desk
                  .edit("Engine default", |project| project.reset_turn(part));
            }
            Some(("phase", part)) => self.phase_input(part, &input),
            _ => {}
         },
      }
   }
}
