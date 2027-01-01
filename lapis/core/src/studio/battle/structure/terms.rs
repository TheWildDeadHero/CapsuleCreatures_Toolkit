//! The panel of the game's words for the engine's concepts.

use std::rc::Rc;

use crate::battle::terms::{TERMS_KEY, Term};
use crate::compilers::battle::texts::PLURAL_RULES;
use crate::json::Json;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, KEY_MARK, Row, Tone};

const NOTE: &str = "The game's words for what the engine calls party, trait, passive, ... Editor labels use them, and \
                    battle texts write {@concept} or {@concept:many} for them. Greyed words are the engine's \
                    defaults; a plural left out is derived by the plural rule.";

/// The columns whose cells can be edited.
const ONE_COLUMN: usize = 1;
const MANY_COLUMN: usize = 2;

/// The panel.
pub struct TermsPanel {
   desk: Desk,
   chosen: Vec<String>,
}

impl TermsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         chosen: Vec::new(),
      }
   }

   /// What the game writes for a concept.
   fn given(&self, concept: &str) -> Option<Json> {
      let terms = self.desk.project.value(TERMS_KEY)?;
      terms.get(concept).cloned()
   }

   fn has_own_plural(&self, concept: &str) -> bool {
      self.given(concept).is_some_and(|given| given.has("many"))
   }

   fn row_of(&self, term: &Term) -> Row {
      let given = self.given(&term.concept);
      let tone = if given.is_none() { Tone::Faint } else { Tone::Plain };
      let source = match given {
         None => "engine default",
         Some(given) if given.has("many") => "game word",
         Some(_) => "game word, plural derived",
      };
      let cells = [&term.concept, &term.one, &term.many].map(String::as_str);
      Row::new(&term.concept, cells.into_iter().chain([source])).toned(tone)
   }

   fn change_word(&mut self, concept: &str, column: usize, text: &str) {
      let project = Rc::clone(&self.desk.project);
      let Ok(now) = project.term(concept) else {
         return;
      };
      let (one, many) = match column {
         ONE_COLUMN => (text.trim(), now.many.as_str()),
         _ => (now.one.as_str(), text.trim()),
      };

      if (one, many) == (now.one.as_str(), now.many.as_str()) {
         return;
      }

      if one.is_empty() {
         self
            .desk
            .say("A word can't be empty (Reset to default gives the engine's word back).");
         return;
      }

      // A derived plural follows the new word; the plural the rule makes anyway is not written.
      let follows = column == ONE_COLUMN && !self.has_own_plural(concept);
      let many = Some(many).filter(|many| !follows && *many != project.derived_plural(one));
      self.desk.edit(&format!("Term {concept}"), |project| {
         project.set_term(concept, Some(one), many)
      });
   }

   fn set_rule(&mut self, rule: &str) {
      let rule = Some(rule).filter(|rule| *rule != PLURAL_RULES[0]);

      if rule != self.desk.project.plural_rule().as_deref() {
         self
            .desk
            .edit("Plural rule", |project| project.set_plural_rule(rule));
      }
   }

   /// The chosen concepts the game has words for.
   fn resettable(&self) -> Vec<String> {
      let chosen = self.chosen.iter();
      chosen
         .filter(|concept| self.given(concept).is_some())
         .cloned()
         .collect()
   }
}

impl Panel for TermsPanel {
   fn id(&self) -> &'static str {
      "terms"
   }

   fn title(&self) -> String {
      "Terms".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let project = &self.desk.project;
      let rule = project.plural_rule().unwrap_or(PLURAL_RULES[0].to_string());
      let columns = [
         ("Concept", CellForm::Text),
         ("Word", CellForm::Edit),
         ("Plural", CellForm::Edit),
         ("", CellForm::Text),
      ];
      let rows = project.terms().iter().map(|term| self.row_of(term)).collect();
      let mut table = Element::table("table", self.chosen.join(&KEY_MARK.to_string()), columns, rows);
      table.many = true;
      let reset = Element::button(
         "reset",
         "Reset to default",
         "The selected concepts use the engine's words again",
      );
      column(
         "terms",
         vec![
            Element::note("note", NOTE),
            choice_of("rule", "Plurals left out:", &rule, PLURAL_RULES),
            table.growing(),
            row("buttons", vec![reset.when(!self.resettable().is_empty())]),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         ("table", Input::EditCell(concept, column @ (ONE_COLUMN | MANY_COLUMN), text)) => {
            self.change_word(concept, *column, text);
         }
         ("table", Input::Value(_)) => self.chosen = input.keys(),
         ("rule", Input::Value(rule)) => self.set_rule(rule),
         ("reset", _) => {
            let concepts = self.resettable();
            self.desk.edit("Reset terms", |project| {
               let mut concepts = concepts.iter();
               concepts.try_for_each(|concept| project.set_term(concept, None, None))
            });
         }
         _ => {}
      }
   }
}
