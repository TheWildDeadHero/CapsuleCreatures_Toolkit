//! The panel of the encounter rules: who leads, and what runs when the walker meets a creature.

use std::rc::Rc;

use crate::battle::effect_owners::owner_reference;
use crate::battle::structure::encounter_rules::{EncounterHandler, LeadRule};
use crate::error::Outcome;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const NOTE: &str = "When the walker meets a creature, the global rules run their `on encounter` handlers, then the \
                    lead's passive and held item (before the pick: the rate, the level range, a bias, a skip); after \
                    the pick `on encounter_made` may re-roll or block it. The ruleset's encounter_rate and \
                    encounter_level pipelines turn the result into the odds and the level.";

const HANDLERS: &str = "handlers";
const PARTY: &str = "party";
const ASK_RULE: &str = "add_global";

/// The line of a rule and its buttons.
struct RuleLine {
   rule: LeadRule,
   /// The ids of the line and its two buttons.
   ids: [&'static str; 3],
   label: &'static str,
   /// What the empty line shows, and what the buttons do.
   tips: [&'static str; 3],
   /// What its edits are called.
   edits: [&'static str; 2],
}

const LINES: [RuleLine; 2] = [
   RuleLine {
      rule: LeadRule::Lead,
      ids: ["when", "when.apply", "when.clear"],
      label: "Leads when",
      tips: [
         "(none: the first member that can battle leads), e.g. level >= 5",
         "State the lead rule",
         "The first member that can battle leads",
      ],
      edits: ["Lead rule", "Clear lead rule"],
   },
   RuleLine {
      rule: LeadRule::Hooks,
      ids: ["hook_when", "hook_when.apply", "hook_when.clear"],
      label: "Hooks' member when",
      tips: [
         "(none: the lead's passive and held item run the hooks), e.g. 1 for the first slot even when fainted",
         "State which member's passive and held item run the encounter hooks",
         "The lead runs them",
      ],
      edits: ["Hooks' member rule", "Clear hooks' member rule"],
   },
];

/// The panel.
pub struct EncounterRulesPanel {
   desk: Desk,
   /// The rules as typed, until they are applied.
   typed: [Option<String>; LINES.len()],
   handlers: Vec<EncounterHandler>,
   /// The row of the chosen handler.
   chosen: Option<usize>,
   party: String,
   preview: String,
}

impl EncounterRulesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         typed: [None, None],
         handlers: Vec::new(),
         chosen: None,
         party: String::new(),
         preview: String::new(),
      }
   }

   fn preview_text(&self) -> Outcome<String> {
      let project = &self.desk.project;
      let lead = project.lead_of_party(&self.party, LeadRule::Lead)?;
      let hooks = project.lead_of_party(&self.party, LeadRule::Hooks)?;
      let party = project.party_records(&self.party)?;
      let member = |slot: usize| {
         let species = party.get(slot).and_then(|member| member.text("species"));
         format!("member {slot} ({})", species.unwrap_or_default())
      };
      let mut text = lead.map_or("nobody leads".to_string(), |slot| {
         format!("{} leads", member(slot))
      });

      if hooks != lead {
         text.push_str(&hooks.map_or("; nobody runs the hooks".to_string(), |slot| {
            format!("; {} runs the hooks", member(slot))
         }));
      }

      Ok(text)
   }

   fn show_preview(&mut self) {
      self.preview = if self.party.is_empty() {
         "(no parties)".to_string()
      } else {
         self
            .preview_text()
            .unwrap_or_else(|problem| format!("(no preview: {})", problem.message()))
      };
   }

   fn rule_line(&self, at: usize) -> Element {
      let line = &LINES[at];
      let now = || self.desk.project.lead_rule(line.rule).unwrap_or_default();
      let text = self.typed[at].clone().unwrap_or_else(now);
      let [id, apply, clear] = line.ids;
      let [hint, apply_tip, clear_tip] = line.tips;
      row(
         &format!("{id}.row"),
         vec![
            Element::line(id, line.label, text)
               .with_hint(hint)
               .growing()
               .taking_enter(),
            Element::button(apply, "Apply", apply_tip),
            Element::button(clear, "Clear", clear_tip),
         ],
      )
   }

   fn lead_box(&self) -> Element {
      let project = &self.desk.project;
      let lead = format!(
         "Leads: {} (its level and the global rules); passive and held item: {}",
         project.lead_text(LeadRule::Lead),
         project.lead_text(LeadRule::Hooks)
      );
      let preview = vec![
         choice_of(PARTY, "Preview with", &self.party, project.party_names()),
         Element::text("preview", &self.preview).growing(),
      ];
      Element::section(
         "lead",
         "Lead",
         true,
         vec![
            Element::text("lead.text", lead),
            self.rule_line(0),
            self.rule_line(1),
            row("preview.row", preview),
         ],
      )
   }

   fn handler_table(&self) -> Element {
      let columns = ["Owner", "Hook", "Source"].map(|title| (title, CellForm::Text));
      let shown = |(at, own): (usize, &EncounterHandler)| {
         let cells = [
            format!("{} {}", own.kind, own.name),
            format!("on {}", own.hook),
            own.file.clone(),
         ];
         Row::new(at.to_string(), cells)
      };
      let chosen = self.chosen.map(|at| at.to_string()).unwrap_or_default();
      let rows = self.handlers.iter().enumerate().map(shown).collect();
      Element::table(HANDLERS, chosen, columns, rows).growing()
   }

   fn apply(&mut self, at: usize) {
      let Some(text) = self.typed[at].take() else {
         return;
      };
      let line = &LINES[at];

      if text.trim() != self.desk.project.lead_rule(line.rule).unwrap_or_default() {
         self
            .desk
            .edit(line.edits[0], |project| project.set_lead_rule(line.rule, &text));
      }
   }

   fn clear(&mut self, at: usize) {
      let line = &LINES[at];
      self.typed[at] = None;

      if self.desk.project.lead_rule(line.rule).is_some() {
         self
            .desk
            .edit(line.edits[1], |project| project.clear_lead_rule(line.rule));
      }
   }
}

impl Panel for EncounterRulesPanel {
   fn id(&self) -> &'static str {
      "encounter_rules"
   }

   fn title(&self) -> String {
      "Encounter rules".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let project = Rc::clone(&self.desk.project);
      self.handlers = project.encounter_handlers().unwrap_or_default();
      self.chosen = self.chosen.filter(|at| *at < self.handlers.len());
      let parties = project.party_names();

      if !parties.contains(&self.party) {
         self.party = parties.into_iter().next().unwrap_or_default();
      }

      self.show_preview();
   }

   fn form(&self) -> Element {
      let stated = |(name, is_stated): (&str, bool)| {
         let source = if is_stated {
            "the ruleset"
         } else {
            "engine default"
         };
         format!("{name} ({source})")
      };
      let pipelines = self.desk.project.encounter_pipelines().into_iter();
      let pipelines: Vec<String> = pipelines.map(stated).collect();
      let buttons = vec![
         Element::button("logic", "Logic...", "Show the selected owner on Logic > Effects")
            .when(self.chosen.is_some()),
         Element::button(
            ASK_RULE,
            "Add global rule...",
            "A game rule with an empty `on encounter` handler (runs before the lead's)",
         ),
      ];
      column(
         "encounter_rules",
         vec![
            Element::note("note", NOTE),
            self.lead_box(),
            Element::text("pipelines", format!("Pipelines: {}", pipelines.join(", "))),
            Element::heading(
               "handlers.title",
               "Logic running the encounter hooks, in run order",
            ),
            self.handler_table(),
            row("buttons", buttons),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      for (at, line) in LINES.iter().enumerate() {
         match line.ids.iter().position(|own| *own == id) {
            Some(0) if input == Input::Enter => self.apply(at),
            Some(0) => self.typed[at] = input.text().map(str::to_string),
            Some(1) => self.apply(at),
            Some(_) => self.clear(at),
            None => {}
         }
      }

      match (id, &input) {
         (HANDLERS, Input::Value(row)) => self.chosen = row.parse().ok(),
         (PARTY, Input::Value(party)) => {
            self.party.clone_from(party);
            self.show_preview();
         }
         ("logic", _) => {
            if let Some(own) = self.chosen.and_then(|at| self.handlers.get(at)) {
               self.desk.open_logic(&owner_reference(&own.kind, &own.name));
            }
         }
         (ASK_RULE, _) => self.desk.ask_name(ASK_RULE, "Add global rule", "Name:", ""),
         _ => {}
      }
   }

   fn answer(&mut self, _id: &str, answer: &Answer) {
      const LABEL: &str = "Add global rule";
      let name = answer.value("name").unwrap_or_default();
      self
         .desk
         .edit(LABEL, |project| project.add_global_rule(name, LABEL));
   }
}
