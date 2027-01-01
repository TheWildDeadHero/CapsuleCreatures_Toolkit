//! A game's own placeholders and terms, as its scripts manifest declares them. Every compiler of texts shown in the
//! field (messages, location names, text tables) encodes them with these.

use std::rc::Rc;

use indexmap::IndexMap;

use super::text_encoder::{self, CodePage, MAX_PLACEHOLDER_CODES, Placeholders, TERM_FORMS};
use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr, repr_text};
use crate::refuse;

/// Party slots without a battle's record layout.
const DEFAULT_PARTY_SIZE: i64 = 6;

/// Digits of the largest value a variable has: the most a variable placeholder prints.
const MAX_VARIABLE_DIGITS: usize = 10;

/// The largest value a variable has.
const MAX_VARIABLE_VALUE: u64 = (1 << 31) - 1;

/// Width of a record role's element when the elements are text codes.
const TEXT_ROLE_WIDTH: u32 = 8;

/// The record roles a script may name without a battle: name, ID, bits of an element and elements.
const ENGINE_ROLES: [(&str, u32, u32, usize); 18] = [
   ("species_key", 0, 32, 1),
   ("seed", 1, 32, 1),
   ("owner_id", 2, 16, 1),
   ("experience", 4, 24, 1),
   ("level", 5, 8, 1),
   ("moves", 6, 16, 4),
   ("pp", 7, 7, 4),
   ("pp_ups", 8, 2, 4),
   ("stat_genes", 9, 5, 6),
   ("stat_training", 10, 8, 6),
   ("stat_awaken", 11, 8, 6),
   ("trait", 12, 5, 1),
   ("passive_selector", 13, 4, 1),
   ("held_item", 14, 16, 1),
   ("current_hp", 15, 16, 1),
   ("primary_status", 16, 8, 1),
   ("nickname", 20, 8, 12),
   ("text_language", 23, 8, 1),
];

/// One role of a creature's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordRole {
   /// ID.
   pub id: u32,
   /// Bits of an element.
   pub width: u32,
   /// Elements.
   pub count: usize,
}

/// The roles of a game's creature records, and how many a party holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordRoles {
   /// The roles by name, in the layout's order.
   pub roles: IndexMap<String, RecordRole>,
   /// Creatures of a party.
   pub party_size: i64,
}

impl Default for RecordRoles {
   /// The engine's own roles: what a game without a battle has.
   fn default() -> Self {
      let role = |&(name, id, width, count): &(&str, u32, u32, usize)| {
         (name.to_string(), RecordRole { id, width, count })
      };
      Self {
         roles: ENGINE_ROLES.iter().map(role).collect(),
         party_size: DEFAULT_PARTY_SIZE,
      }
   }
}

/// What a placeholder is replaced by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingKind {
   /// A name the game fills in, with room for some characters.
   Name,
   /// A script variable's value.
   Variable,
   /// A term.
   Term,
   /// A role of a party member's record.
   Record,
}

impl BindingKind {
   /// Every kind, in the engine's order.
   pub const ALL: [Self; 4] = [Self::Name, Self::Variable, Self::Term, Self::Record];

   /// The key that gives a binding this kind.
   pub fn key(self) -> &'static str {
      match self {
         Self::Name => "name",
         Self::Variable => "var",
         Self::Term => "term",
         Self::Record => "record",
      }
   }

   /// The other key such a binding may have.
   pub fn extra_key(self) -> Option<&'static str> {
      match self {
         Self::Name | Self::Variable => None,
         Self::Term => Some("form"),
         Self::Record => Some("slot"),
      }
   }
}

/// One placeholder's binding.
#[derive(Clone, Debug)]
pub struct Binding {
   /// Its kind.
   pub kind: BindingKind,
   /// What the kind's key holds.
   pub value: Json,
   /// The other keys.
   pub extra: JsonObject,
   /// Most characters it prints.
   pub width: usize,
}

impl Binding {
   /// The form of a term's binding.
   pub fn form(&self) -> Json {
      self.extra.get("form").cloned().unwrap_or(TERM_FORMS[0].into())
   }
}

/// A scripts manifest's placeholders and terms.
#[derive(Clone, Debug)]
pub struct FieldPlaceholders {
   /// The code page of the terms.
   pub page: Rc<CodePage>,
   /// The record roles a binding may name.
   pub records: RecordRoles,
   /// Whether the manifest declares placeholders: its texts have markup then.
   pub is_declared: bool,
   /// Terms by concept, when the manifest has some.
   pub terms: Option<Json>,
   /// The argument of each placeholder.
   pub codes: Placeholders,
   /// The binding of each placeholder.
   pub bindings: IndexMap<String, Binding>,
}

/// Whether a term is a text, or an object with at least the form for one.
fn is_term(term: &Json) -> bool {
   term.as_text().is_some() || term.text(TERM_FORMS[0]).is_some()
}

impl FieldPlaceholders {
   /// Reads a scripts manifest. The messages do not begin with a file: the engine's own say "manifest: " there.
   pub fn new(manifest: &Json, page: Rc<CodePage>, records: Option<RecordRoles>) -> Outcome<Self> {
      let empty = JsonObject::new();
      let declared = match manifest.get("placeholders") {
         None => &empty,
         Some(Json::Object(declared)) => declared,
         Some(_) => refuse!("placeholders: an object of name -> binding"),
      };
      let terms = manifest.given("terms");

      if terms.is_some_and(|terms| terms.as_object().is_none_or(|terms| !terms.values().all(is_term))) {
         refuse!("terms: an object of concept -> \"text\" or {{\"one\": text, \"many\": text}}");
      }

      let names: Vec<Json> = declared.keys().map(|name| name.as_str().into()).collect();
      let mut placeholders = Self {
         page,
         records: records.unwrap_or_default(),
         is_declared: manifest.has("placeholders"),
         terms: terms.cloned(),
         codes: text_encoder::field_placeholders(&names, "placeholders")?,
         bindings: IndexMap::new(),
      };

      for (name, binding) in declared {
         let binding = placeholders.read_binding(name, binding)?;
         placeholders.bindings.insert(name.clone(), binding);
      }

      Ok(placeholders)
   }

   fn read_binding(&self, name: &str, binding: &Json) -> Outcome<Binding> {
      let at = format!("placeholder {{{name}}}");
      let kinds: Vec<BindingKind> = BindingKind::ALL
         .into_iter()
         .filter(|kind| binding.has(kind.key()))
         .collect();
      let (&[kind], Some(entries)) = (kinds.as_slice(), binding.as_object()) else {
         refuse!(
            "{at}: a binding with one of {}",
            BindingKind::ALL.map(BindingKind::key).join(", ")
         );
      };
      let mut unknown: Vec<&str> = entries
         .keys()
         .map(String::as_str)
         .filter(|&key| key != kind.key() && Some(key) != kind.extra_key())
         .collect();
      unknown.sort_unstable();

      if !unknown.is_empty() {
         refuse!("{at}: unknown keys {}", repr(&Json::array(unknown)));
      }

      let mut extra = entries.clone();
      let value = extra.shift_remove(kind.key()).unwrap_or_default();
      let mut made = Binding {
         kind,
         value,
         extra,
         width: 0,
      };
      made.width = self.width(&made, &at)?;
      Ok(made)
   }

   /// Checks a binding's values and gives the most characters it prints.
   fn width(&self, binding: &Binding, at: &str) -> Outcome<usize> {
      let value = &binding.value;

      match binding.kind {
         BindingKind::Name => match value.as_integer().and_then(|room| usize::try_from(room).ok()) {
            Some(room) if (1..=MAX_PLACEHOLDER_CODES).contains(&room) => Ok(room),
            _ => refuse!("{at}: a name slot holds 1-{MAX_PLACEHOLDER_CODES} characters"),
         },
         BindingKind::Variable => match value {
            Json::Text(_) => Ok(MAX_VARIABLE_DIGITS),
            _ => refuse!("{at}: var names a declared variable"),
         },
         BindingKind::Term => Ok(self.term_codes(at, value, &binding.form())?.len() - 1),
         BindingKind::Record => {
            let name = value.as_text().unwrap_or_default();
            let Some(role) = self.records.roles.get(name) else {
               let known: Vec<&str> = self.records.roles.keys().map(String::as_str).collect();
               refuse!("{at}: record names a record role ({})", known.join(", "));
            };
            let slot = binding.extra.get("slot").map_or(Some(0), Json::as_integer);

            if slot.is_none_or(|slot| !(0..self.records.party_size).contains(&slot)) {
               refuse!("{at}: slot is a party slot, 0-{}", self.records.party_size - 1);
            }

            let largest = (1u64 << role.width) - 1;
            Ok(match self.text_codes(name) {
               0 => largest.min(MAX_VARIABLE_VALUE).to_string().len(),
               codes => codes,
            })
         }
      }
   }

   /// How many text codes a record's role prints; 0 when it prints a number.
   pub fn text_codes(&self, role: &str) -> usize {
      match self.records.roles.get(role) {
         Some(role) if role.width == TEXT_ROLE_WIDTH && role.count > 1 => {
            role.count.min(MAX_PLACEHOLDER_CODES)
         }
         _ => 0,
      }
   }

   /// The codes of a term's text in a form, ending with the end code.
   pub fn term_codes(&self, at: &str, concept: &Json, form: &Json) -> Outcome<Vec<u8>> {
      let terms = self.terms.as_ref();
      let found = concept
         .as_text()
         .and_then(|concept| terms?.get(concept).map(|term| (concept, term)));
      let Some((concept, term)) = found else {
         let known: Vec<&str> = terms
            .and_then(Json::as_object)
            .into_iter()
            .flat_map(|terms| terms.keys().map(String::as_str))
            .collect();
         let known = if known.is_empty() {
            "none".to_string()
         } else {
            known.join(", ")
         };
         refuse!("{at}: term names a concept of \"terms\" ({known})");
      };
      let [one, many] = TERM_FORMS;
      let Some(form) = form.as_text().filter(|form| TERM_FORMS.contains(form)) else {
         refuse!("{at}: form is {one} or {many}");
      };
      let text = match term {
         Json::Text(text) => (form == one).then_some(text.as_str()),
         forms => forms.text(form),
      };
      let Some(text) = text else {
         refuse!(
            "{at}: term {} has no {} form",
            repr_text(concept),
            repr_text(form)
         );
      };
      let codes = self.page.encode_text(text, at, None)?;

      if codes.len() - 1 > MAX_PLACEHOLDER_CODES {
         refuse!("{at}: the term's text is longer than {MAX_PLACEHOLDER_CODES} characters");
      }

      Ok(codes)
   }

   /// The codes of the terms bound to placeholders, by argument, without their end.
   pub fn terms_by_argument(&self) -> Outcome<IndexMap<u8, Vec<u8>>> {
      let mut found = IndexMap::new();

      for (name, binding) in &self.bindings {
         if binding.kind == BindingKind::Term {
            let mut codes = self.term_codes(name, &binding.value, &binding.form())?;
            codes.truncate(codes.len() - 1);
            found.insert(self.codes[name.as_str()], codes);
         }
      }

      Ok(found)
   }

   /// Encodes a text of the field, ending with the end code.
   pub fn encode(&self, text: Option<&Json>, at: &str) -> Outcome<Vec<u8>> {
      self.page.encode_field(text, at, &self.codes, self.terms.as_ref())
   }
}

/// Encodes a text of an asset: field text with the game's placeholders when there are some, else plain characters.
pub fn encode_asset_text(
   text: Option<&Json>,
   at: &str,
   page: &CodePage,
   field: Option<&FieldPlaceholders>,
) -> Outcome<Vec<u8>> {
   match field {
      Some(field) => field.encode(text, at),
      None => page.encode(text, at, None),
   }
}
