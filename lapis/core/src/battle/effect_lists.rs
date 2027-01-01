//! The names effect logic can use, by list, from what the manifests hold now.

use indexmap::IndexMap;

use super::project::BattleProject;
use crate::compilers::battle::combine::{item_roles, qualified_roles, record_places, slot_roles};
use crate::compilers::battle::conditions::{STATUS_TEXTS, WEATHER_TEXTS};
use crate::compilers::battle::context::LISTS as CONTEXT_LISTS;
use crate::compilers::battle::growth::form_names;
use crate::compilers::battle::logic::{CatalogScope, battle_catalog};
use crate::compilers::battle::texts::declared_messages;
use crate::compilers::effects::Catalog;
use crate::error::Outcome;
use crate::json::{Json, JsonObject};

/// The names of each list.
pub type NameLists = IndexMap<String, Vec<String>>;

/// The resources of the structure.
const RESOURCES: &str = "resources";

/// The volatiles that count, and those that keep a word.
const COUNTERS: &str = "counters";
const WORDS: &str = "words";

/// The combination methods, the roles of their slots, and those of their item slots.
const METHODS: &str = "combine_methods";
const SLOTS: &str = "combine_slots";
const ITEM_SLOTS: &str = "combine_items";

/// Lists whose entries have names, in the order their names are looked up.
const ENTRY_LISTS: [&str; 9] = [
   "types",
   "categories",
   "statuses",
   "weathers",
   "moves",
   "items",
   "passives",
   "species",
   RESOURCES,
];

/// The conditions with records of their own.
const CONDITION_LISTS: [&str; 3] = ["volatiles", "side_conditions", "field_conditions"];

/// The kind of a stage that a stat has.
const STAT_KIND: &str = "stat";

/// The names of the entries of a list.
fn entry_names(data: &Json, key: &str) -> Vec<String> {
   let names = data.entries(key).iter().filter_map(|entry| entry.text("name"));
   names.map(str::to_string).collect()
}

/// The texts of a list of words.
fn words(data: &Json, key: &str) -> Vec<String> {
   let words = data.entries(key).iter().filter_map(Json::as_text);
   words.map(str::to_string).collect()
}

/// The names of an object's entries.
fn keys(value: Option<&Json>) -> Vec<String> {
   let entries = value.and_then(Json::as_object).into_iter().flatten();
   entries.map(|(name, _)| name.clone()).collect()
}

/// The name of a stage; a stat's has the stat's unless it says otherwise.
fn stage_name(stage: &Json) -> Option<&str> {
   let is_stat = match stage.get("kind") {
      Some(kind) => kind.as_text() == Some(STAT_KIND),
      None => stage.has("stat"),
   };
   match stage.get("name") {
      Some(name) => name.as_text(),
      None => stage.text("stat").filter(|_| is_stat),
   }
}

/// Numbers the texts of conditions.
#[derive(Default)]
struct TextNumbers {
   next: i64,
}

impl TextNumbers {
   /// The texts an entry gives, with a number each; only some slots count for kinds with fixed ones.
   fn of(&mut self, entry: &Json, slots: Option<&[&str]>) -> Json {
      let given = entry.get("texts").and_then(Json::as_object);
      let mut numbered = JsonObject::new();

      for (slot, value) in given.into_iter().flatten() {
         if !value.is_null() && slots.is_none_or(|slots| slots.contains(&slot.as_str())) {
            numbered.insert(slot.clone(), self.next.into());
            self.next += 1;
         }
      }

      Json::Object(numbered)
   }
}

/// The conditions as the effect compiler's structure lists them.
fn condition_entries(data: &Json) -> Json {
   let mut texts = TextNumbers::default();
   let named = |key: &str| {
      let entries = data.entries(key).iter();
      entries.filter(|entry| entry.text("name").is_some())
   };
   let name = |entry: &Json| Json::from(entry.text("name").unwrap_or_default());
   let turns = |entry: &Json| {
      let turns = entry.get("turns");
      let number = turns.and_then(|turns| turns.as_integer().or(turns.as_bool().map(i64::from)));
      Json::from(number.unwrap_or_default())
   };
   let is_true = |entry: &Json, key: &str| entry.get(key).is_some_and(Json::is_true);
   let mut lists = Json::Object(JsonObject::new());
   let mut statuses = Vec::new();

   for status in named("statuses") {
      let texts = texts.of(status, Some(&STATUS_TEXTS));
      statuses.push(Json::object([("name", name(status)), ("texts", texts)]));
   }

   lists.set("statuses", Json::Array(statuses));
   let mut weathers = Vec::new();

   for weather in named("weathers") {
      let texts = texts.of(weather, Some(&WEATHER_TEXTS));
      weathers.push(Json::object([
         ("name", name(weather)),
         ("texts", texts),
         ("turns", turns(weather)),
      ]));
   }

   lists.set("weathers", Json::Array(weathers));
   let mut volatiles = Vec::new();

   for volatile in named("volatiles") {
      let counts =
         is_true(volatile, "counter") || volatile.list("duration").is_some() || volatile.has("chain");
      volatiles.push(Json::object([
         ("name", name(volatile)),
         ("counter", counts.into()),
         ("word", is_true(volatile, "word").into()),
         ("texts", texts.of(volatile, None)),
      ]));
   }

   lists.set("volatiles", Json::Array(volatiles));

   for key in ["side_conditions", "field_conditions"] {
      let mut conditions = Vec::new();

      for condition in named(key) {
         conditions.push(Json::object([
            ("name", name(condition)),
            ("turns", turns(condition)),
            ("texts", texts.of(condition, None)),
         ]));
      }

      lists.set(key, Json::Array(conditions));
   }

   lists
}

/// A combination method as far as the names of its slots go.
struct MethodSlots {
   name: String,
   roles: Vec<String>,
   records: Vec<Option<usize>>,
}

/// The roles of the combination methods' slots.
struct SlotRoles {
   /// The place of each record role.
   records: IndexMap<String, Option<usize>>,
   /// The same with the method's name in front.
   qualified: IndexMap<String, Option<usize>>,
   /// The slot of each item role.
   items: IndexMap<String, Option<usize>>,
}

impl SlotRoles {
   fn of(data: &Json) -> Self {
      let methods = data.entries(METHODS).iter();
      let methods = methods.filter(|method| method.as_object().is_some());
      let methods: Vec<MethodSlots> = methods
         .map(|method| {
            let slots = method
               .get("inputs")
               .map_or(&[][..], |inputs| inputs.entries("slots"));
            let slots: Vec<Json> = slots
               .iter()
               .filter(|slot| slot.as_object().is_some())
               .cloned()
               .collect();
            let role = |slot: &Json| slot.get("role").map(crate::json::plain).unwrap_or_default();
            MethodSlots {
               name: method.get("name").map_or("None".to_string(), crate::json::plain),
               roles: slots.iter().map(role).collect(),
               records: record_places(&slots),
            }
         })
         .collect();
      let slots = methods.iter();
      let slots: Vec<_> = slots
         .map(|method| {
            let roles: Vec<&str> = method.roles.iter().map(String::as_str).collect();
            (method.name.as_str(), roles, method.records.as_slice())
         })
         .collect();
      Self {
         records: slot_roles(&slots),
         qualified: qualified_roles(&slots),
         items: item_roles(&slots),
      }
   }
}

impl BattleProject {
   /// The names effect logic can use, by list.
   pub fn logic_name_lists(&self) -> NameLists {
      let data = self.merged();
      let mut lists = NameLists::new();
      let mut add = |key: &str, names: Vec<String>| {
         lists.insert(key.to_string(), names);
      };

      for key in ENTRY_LISTS {
         add(key, entry_names(&data, key));
      }

      add("stats", entry_names(&data, "stats"));
      let stages = data.entries("stages").iter().filter_map(stage_name);
      add("stages", stages.map(str::to_string).collect());

      for key in CONDITION_LISTS {
         add(key, entry_names(&data, key));
      }

      let conditions = condition_entries(&data);

      for (key, field) in [(COUNTERS, "counter"), (WORDS, "word")] {
         let volatiles = conditions.entries("volatiles").iter();
         let having = volatiles.filter(|own| own.get(field) == Some(&Json::Bool(true)));
         add(
            key,
            having
               .filter_map(|own| own.text("name").map(str::to_string))
               .collect(),
         );
      }

      add("move_flags", words(&data, "move_flags"));
      add("texts", keys(data.get("texts")));
      add("tags", words(&data, "tags"));
      add("cues", words(&data, "cues"));
      let messages = declared_messages(data.get("messages").unwrap_or(&Json::Null));
      add("messages", messages.into_iter().flatten().collect());
      add("points", keys(self.ruleset().data().get("points")));
      add("roles", self.role_names());

      for key in [
         "species_fields",
         "delayed_hits",
         "ai_profiles",
         "field_effects",
         "step_effects",
         METHODS,
      ] {
         add(key, entry_names(&data, key));
      }

      let roles = SlotRoles::of(&data);
      add(SLOTS, roles.records.keys().cloned().collect());
      let items = roles.items.iter().filter(|(_, slot)| slot.is_some());
      add(ITEM_SLOTS, items.map(|(role, _)| role.clone()).collect());
      add("forms", form_names(data.entries("species")));

      for key in CONTEXT_LISTS {
         add(key, self.logic_names(key));
      }

      lists
   }

   /// The names of the moves' resources.
   pub fn move_resource_names(&self) -> Vec<String> {
      let resources = self.list(RESOURCES);
      let of_moves = resources
         .iter()
         .filter(|resource| resource.text("scope") == Some("move"));
      of_moves
         .filter_map(|resource| resource.text("name").map(str::to_string))
         .collect()
   }

   /// The names effect logic can use, as the effect compiler takes them.
   pub fn effect_catalog(&self) -> Outcome<Catalog> {
      let lists = self.logic_name_lists();
      let data = self.merged();
      let mut names = Json::Object(JsonObject::new());

      for (key, own) in &lists {
         names.set(key, Json::array(own.iter().map(String::as_str)));
      }

      let resources = data.entries(RESOURCES).iter();
      let resources = resources.filter(|resource| resource.text("name").is_some());
      let resource = |resource: &Json| {
         Json::object([
            ("name", resource.text("name").unwrap_or_default().into()),
            ("scope", resource.get("scope").cloned().unwrap_or_default()),
         ])
      };
      names.set(RESOURCES, Json::array(resources.map(resource)));
      let messages = declared_messages(data.get("messages").unwrap_or(&Json::Null));
      names.set("messages", Json::array(messages.into_iter().map(Json::from)));
      let roles = SlotRoles::of(&data);
      let role = |(name, input): (String, Option<usize>)| {
         Json::object([("name", name.into()), ("input", input.into())])
      };
      let records = roles.records.into_iter().chain(roles.qualified);
      names.set(SLOTS, Json::array(records.map(role)));
      names.set(ITEM_SLOTS, Json::array(roles.items.into_iter().map(role)));
      let own = |key: &str| lists.get(key).map_or(&[][..], Vec::as_slice);
      let layout = self.compile_record().ok();
      battle_catalog(&CatalogScope {
         names: &names,
         stages: own("stages"),
         layout: layout.as_ref(),
         points: own("points").iter().map(String::as_str).collect(),
         texts: own("texts"),
         cues: own("cues"),
         conditions: &condition_entries(&data),
      })
   }
}
