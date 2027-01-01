//! The game's own words for the engine's concepts.

use super::kinds::Kind;
use super::project::BattleProject;
use crate::compilers::battle::texts::{PLURAL_KEY, PLURAL_RULES, compile_terms, plural_of};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, repr_text};
use crate::refuse;

/// The structure's key of the words.
pub const TERMS_KEY: &str = "terms";

/// A concept's word and its plural.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
   /// The concept.
   pub concept: String,
   /// The word for one.
   pub one: String,
   /// The word for many.
   pub many: String,
}

/// The words of a game that sets none.
pub fn default_terms() -> Vec<Term> {
   let compiled = compile_terms(&Json::Object(JsonObject::new()), TERMS_KEY).unwrap_or_default();
   let concepts = compiled.as_object().into_iter().flatten();
   let text = |forms: &Json, form: &str| forms.text(form).unwrap_or_default().to_string();
   concepts
      .map(|(concept, forms)| Term {
         concept: concept.clone(),
         one: text(forms, "one"),
         many: text(forms, "many"),
      })
      .collect()
}

fn unknown_concept(concept: &str) -> StudioError {
   let known: Vec<String> = default_terms().into_iter().map(|term| term.concept).collect();
   StudioError::new(format!(
      "unknown concept {} (concepts: {})",
      repr_text(concept),
      known.join(", ")
   ))
}

impl BattleProject {
   /// The rule that makes plurals; nothing when the game sets none.
   pub fn plural_rule(&self) -> Option<String> {
      self.value(TERMS_KEY)?.text(PLURAL_KEY).map(str::to_string)
   }

   /// Sets the rule that makes plurals, or goes back to the default, inside a step of the battle.
   pub fn set_plural_rule(&self, rule: Option<&str>) -> Outcome<()> {
      if let Some(rule) = rule.filter(|rule| !PLURAL_RULES.contains(rule)) {
         refuse!(
            "plural rules: {}; got {}",
            PLURAL_RULES.join(", "),
            repr_text(rule)
         );
      }

      self.amend(TERMS_KEY, |data| {
         let terms = data.object_or_new(TERMS_KEY);

         match rule {
            Some(rule) => terms.set(PLURAL_KEY, rule),
            None => {
               terms.remove(PLURAL_KEY);
            }
         }
      });
      Ok(())
   }

   /// The plural a word gets when the game writes none.
   pub fn derived_plural(&self, word: &str) -> String {
      let rule = self.plural_rule().unwrap_or(PLURAL_RULES[0].to_string());
      plural_of(word, &rule)
   }

   /// Every concept's words: the game's, or the default ones.
   pub fn terms(&self) -> Vec<Term> {
      let given = self
         .value(TERMS_KEY)
         .map(|terms| terms.clone())
         .unwrap_or_default();
      let mut terms = default_terms();

      for term in &mut terms {
         let own = given.get(&term.concept);
         let one = own.and_then(|own| own.as_text().or_else(|| own.text("one")));
         let Some(one) = one else {
            continue;
         };
         let many = match own.and_then(|own| own.get("many")) {
            None => Some(self.derived_plural(one)),
            Some(many) => many.as_text().map(str::to_string),
         };

         if let Some(many) = many {
            term.one = one.to_string();
            term.many = many;
         }
      }

      terms
   }

   /// The words as texts with `{@concept}` read them.
   pub fn terms_table(&self) -> Json {
      let forms = |term: Term| {
         let forms = Json::object([("one", term.one.into()), ("many", term.many.into())]);
         (term.concept, forms)
      };
      Json::Object(self.terms().into_iter().map(forms).collect())
   }

   /// A concept's words.
   pub fn term(&self, concept: &str) -> Outcome<Term> {
      let mut terms = self.terms().into_iter();
      terms
         .find(|term| term.concept == concept)
         .ok_or_else(|| unknown_concept(concept))
   }

   /// The game's word for a kind of entry.
   pub fn kind_label(&self, kind: Kind, is_many: bool) -> String {
      match self.term(kind.singular()) {
         Ok(term) if is_many => term.many,
         Ok(term) => term.one,
         Err(_) => kind.singular().to_string(),
      }
   }

   /// Sets a concept's word and plural (without one, the rule makes it), or goes back to the default, inside a step
   /// of the battle.
   pub fn set_term(&self, concept: &str, word: Option<&str>, many: Option<&str>) -> Outcome<()> {
      if !default_terms().iter().any(|term| term.concept == concept) {
         return Err(unknown_concept(concept));
      }

      let value = match word.map(str::trim) {
         Some("") => refuse!("a term can't be empty"),
         Some(one) => Some(match many {
            Some(many) => Json::object([("one", one.into()), ("many", many.trim().into())]),
            None => one.into(),
         }),
         None => None,
      };
      self.amend(TERMS_KEY, |data| {
         let terms = data.object_or_new(TERMS_KEY);

         match value {
            Some(value) => terms.set(concept, value),
            None => {
               terms.remove(concept);
            }
         }
      });
      Ok(())
   }
}
