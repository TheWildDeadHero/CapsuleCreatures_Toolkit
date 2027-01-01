//! Calls: lists of contacts, and the methods a game calls them with.

use std::rc::Rc;

use super::combine::{
   Combinations, CombineScope, CombineSource, ExpressionKind, NO_EXPRESSION, ScopeSlots, base_stages,
   requirement_scope,
};
use super::common::{
   U16_MAX, check_keys, integer, integer_or, is_lower_name, joined, name_of, names_of, number, part, position,
};
use super::field::is_text_up_to;
use super::growth::Growth;
use super::layout::name_hash;
use super::limits::PlatformLimits;
use super::nursery::{single_role, step_position};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The structure's calls.
pub const CALLS_KEY: &str = "calls";

/// The lists of contacts.
pub const LISTS_KEY: &str = "lists";

/// The ways to call.
pub const METHODS_KEY: &str = "methods";

/// The scripts of what happens.
pub const SCRIPTS_KEY: &str = "scripts";

/// Before a list's name in its save key.
const LIST_KEY_PREFIX: &str = "call_list:";

/// Before a method's name in its save key.
const METHOD_KEY_PREFIX: &str = "call_method:";

/// Longest name.
pub const MAX_NAME_CHARS: usize = 24;

/// Longest label.
pub const MAX_LABEL_CHARS: usize = 16;

/// Most contacts of a list.
pub const MAX_CAPACITY: i64 = 254;

/// Who calls.
pub const DIRECTIONS: [&str; 2] = ["outgoing", INCOMING];

/// A call the game gets.
pub const INCOMING: &str = "incoming";

/// When a call changes the contact's record.
pub const MOMENTS: [&str; 4] = ["answered", "unanswered", "arrived", "lost"];

/// What scripts run for.
pub const EVENTS: [&str; 3] = ["ring", "arrive", "lose"];

/// The creatures of a call.
pub const RECORDS: [&str; 2] = ["callee", "caller"];

/// What a call's expressions know of the contacts.
pub const CALL_PARTS: [&str; 4] = ["calls", "contacts", "alike", "coming"];

/// The parts the odds are out of when they do not say.
pub const DEFAULT_OUT_OF: i64 = 100;

/// No step effect checks a call.
const NO_CHECK: i64 = 0xFF;

/// The flag of a method whose contact arrives.
pub const ARRIVES: i64 = 1;

/// The keys of a list of contacts.
const LIST_KEYS: [&str; 4] = ["name", "label", "capacity", "accepts"];

/// The keys of a method.
const CALL_METHOD_KEYS: [&str; 11] = [
   "name",
   "label",
   "list",
   "direction",
   "check",
   "requires",
   "odds",
   "fee",
   "arrives",
   "rest",
   "changes",
];

/// What a call section declares, without its expressions.
#[derive(Clone, Debug, Default)]
pub struct CallNames<'a> {
   /// The lists of contacts.
   pub lists: Vec<&'a str>,
   /// The methods.
   pub methods: Vec<CallMethodName<'a>>,
   /// The scripts by event.
   pub scripts: Json,
}

/// A method of calls by name.
#[derive(Clone, Copy, Debug)]
pub struct CallMethodName<'a> {
   /// Its name.
   pub name: &'a str,
   /// The number of its list.
   pub list: usize,
   /// Whether the game gets the call.
   pub is_incoming: bool,
}

/// Every expression of the calls, right or wrong.
pub fn call_texts(battle: &Json) -> Vec<&str> {
   let source = part(battle, CALLS_KEY);
   let lists = source.entries(LISTS_KEY).iter();
   let mut texts: Vec<Option<&str>> = lists.map(|list| list.text("accepts")).collect();

   for method in source.entries(METHODS_KEY) {
      let arrives = part(method, "arrives");
      texts.extend([
         method.text("requires"),
         part(method, "odds").text("value"),
         part(method, "fee").text("value"),
         arrives.text("after"),
         part(arrives, "odds").text("value"),
         method.text("rest"),
      ]);

      for moment in MOMENTS {
         let changes = part(method, "changes").entries(moment);
         texts.extend(changes.iter().map(|change| change.text("value")));
      }
   }

   texts.into_iter().flatten().collect()
}

/// The entries of a list with names of their own.
fn named<'a>(source: &'a Json, key: &str, keys: &[&str], at: &str) -> Outcome<&'a [Json]> {
   let entries = match source.get(key) {
      None => &[][..],
      Some(Json::Array(entries)) => entries,
      Some(_) => refuse!("{at}.{key}: a list"),
   };

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}.{key}[{index}]");
      check_keys(entry, keys, &at)?;
      let name = entry
         .text("name")
         .filter(|name| name.len() <= MAX_NAME_CHARS && is_lower_name(name));
      let Some(name) = name else {
         refuse!("{at}.name: 1 to {MAX_NAME_CHARS} lower-case letters, digits and _ (a letter first)");
      };

      if entries[..index].iter().any(|other| name_of(other) == name) {
         refuse!("{at}.name: {} is there twice", repr_text(name));
      }

      if !is_text_up_to(&label_of(entry), MAX_LABEL_CHARS) {
         refuse!("{at}.label: 1 to {MAX_LABEL_CHARS} letters");
      }
   }

   Ok(entries)
}

/// The label of an entry: the beginning of its name when it has none.
fn label_of(entry: &Json) -> Json {
   let start = || {
      name_of(entry)
         .chars()
         .take(MAX_LABEL_CHARS)
         .collect::<String>()
         .into()
   };
   entry.get("label").cloned().unwrap_or_else(start)
}

/// What the calls of a structure are named.
pub fn call_names<'a>(battle: &'a Json, at: &str) -> Outcome<CallNames<'a>> {
   let Some(source) = battle.given(CALLS_KEY) else {
      return Ok(CallNames::default());
   };
   let at = format!("{at}: {CALLS_KEY}");
   check_keys(source, &[LISTS_KEY, METHODS_KEY, SCRIPTS_KEY], &at)?;
   let lists = names_of(named(source, LISTS_KEY, &LIST_KEYS, &at)?);

   if lists.is_empty() {
      refuse!("{at}.{LISTS_KEY}: a list of one or more contact lists");
   }

   let mut methods = Vec::new();

   for (index, method) in named(source, METHODS_KEY, &CALL_METHOD_KEYS, &at)?
      .iter()
      .enumerate()
   {
      let at = format!("{at}.{METHODS_KEY}[{index}]");
      let Some(list) = position(&lists, method.get("list")) else {
         refuse!(
            "{at}.list: {} is not a contact list ({})",
            repr(part(method, "list")),
            lists.join(", ")
         );
      };
      let direction = match method.get("direction") {
         None => Some(0),
         given => position(&DIRECTIONS, given),
      };
      let Some(direction) = direction else {
         refuse!("{at}.direction: one of {}", DIRECTIONS.join(", "));
      };
      methods.push(CallMethodName {
         name: name_of(method),
         list,
         is_incoming: DIRECTIONS[direction] == INCOMING,
      });
   }

   let scripts = source
      .get(SCRIPTS_KEY)
      .cloned()
      .unwrap_or_else(|| Json::Object(Default::default()));
   check_keys(&scripts, &EVENTS, &format!("{at}.{SCRIPTS_KEY}"))?;

   for (event, script) in scripts.as_object().into_iter().flatten() {
      if script.as_text().is_none_or(str::is_empty) {
         refuse!("{at}.{SCRIPTS_KEY}.{event}: a script name (or leave it out)");
      }
   }

   Ok(CallNames {
      lists,
      methods,
      scripts,
   })
}

/// Compiles the calls of a battle.
struct CallCompiler<'a> {
   source: &'a CombineSource<'a>,
   steps: &'a [Json],
   scope: CombineScope,
   combinations: &'a mut Combinations,
}

/// Refuses a part without a value.
fn required_value<'a>(source: &'a Json, at: &str) -> Outcome<&'a Json> {
   match source.given("value") {
      Some(value) => Ok(value),
      None => refuse!("{at}.value: an expression (the ruleset language) or a number"),
   }
}

impl CallCompiler<'_> {
   /// The number of an expression, or of a number written as one.
   fn value(&mut self, text: &Json, owner: &str, at: &str) -> Outcome<i64> {
      let text = match text {
         Json::Null => return Ok(NO_EXPRESSION),
         Json::Integer(number) => Json::Text(number.to_string()),
         text => text.clone(),
      };
      let expressions = &mut self.combinations.expressions;
      self
         .scope
         .compile(&text, ExpressionKind::Base, expressions, owner, at)
   }

   /// The expression of some odds, and what they are out of.
   fn odds(&mut self, source: &Json, owner: &str, at: &str) -> Outcome<(i64, i64)> {
      if source.is_null() {
         return Ok((NO_EXPRESSION, DEFAULT_OUT_OF));
      }

      check_keys(source, &["value", "out_of"], at)?;
      let value = self.value(required_value(source, at)?, owner, &format!("{at}.value"))?;
      let out_of = integer_or(
         source,
         "out_of",
         DEFAULT_OUT_OF,
         (1, U16_MAX),
         &format!("{at}.out_of"),
      )?;
      Ok((value, out_of))
   }

   /// What a call changes in the contact's record, by moment.
   fn changes(&mut self, source: &Json, owner: &str, at: &str) -> Outcome<Vec<Vec<Json>>> {
      let empty = Json::Object(Default::default());
      let source = if source.is_null() { &empty } else { source };
      check_keys(source, &MOMENTS, at)?;
      let mut changes = Vec::new();

      for moment in MOMENTS {
         let at = format!("{at}.{moment}");
         let rows = match source.get(moment) {
            None => &[][..],
            Some(Json::Array(rows)) => rows,
            Some(_) => refuse!("{at}: a list of changes"),
         };
         let mut made = Vec::new();

         for (index, row) in rows.iter().enumerate() {
            let at = format!("{at}[{index}]");
            check_keys(row, &["role", "value"], &at)?;
            let name = part(row, "role");
            let (role, highest) = single_role(self.source.layout, name, &format!("{at}.role"))?;
            let owner = format!("{owner} {moment} {}", name.as_text().unwrap_or_default());
            let value = self.value(required_value(row, &at)?, &owner, &format!("{at}.value"))?;
            made.push(Json::object([
               ("role", role.into()),
               ("role_name", name.clone()),
               ("top", highest.into()),
               ("value", value.into()),
            ]));
         }

         changes.push(made);
      }

      Ok(changes)
   }

   fn list(&mut self, entry: &Json, first: i64, at: &str) -> Outcome<Json> {
      let name = name_of(entry);
      let capacity = integer(
         part(entry, "capacity"),
         1,
         MAX_CAPACITY,
         &format!("{at}.capacity"),
      )?;
      let label = label_of(entry);
      let codes = self.source.texts.text(&label, &format!("{at}.label"))?;
      let owner = format!("{name} accepts");
      let accepts = self.value(part(entry, "accepts"), &owner, &format!("{at}.accepts"))?;
      Ok(Json::object([
         ("name", name.into()),
         ("label", label),
         ("label_text", codes),
         ("key", name_hash(&format!("{LIST_KEY_PREFIX}{name}")).into()),
         ("first", first.into()),
         ("capacity", capacity.into()),
         ("accepts", accepts.into()),
      ]))
   }

   fn method(&mut self, entry: &Json, known: &CallMethodName<'_>, at: &str) -> Outcome<Json> {
      let name = known.name;
      let label = label_of(entry);
      let given_check = part(entry, "check");
      let given_fee = part(entry, "fee");
      let mut check = NO_CHECK;

      if known.is_incoming {
         check = step_position(self.steps, given_check, &format!("{at}.check"))? as i64;

         if !given_fee.is_null() {
            refuse!("{at}.fee: only an outgoing call has a fee");
         }
      } else if !given_check.is_null() {
         refuse!("{at}.check: only an incoming call is checked by a step effect");
      }

      let mut fee = NO_EXPRESSION;

      if !given_fee.is_null() {
         let at = format!("{at}.fee");
         check_keys(given_fee, &["value"], &at)?;
         let value = required_value(given_fee, &at)?;
         fee = self.value(value, &format!("{name} fee"), &format!("{at}.value"))?;
      }

      let (odds, out_of) = self.odds(
         part(entry, "odds"),
         &format!("{name} odds"),
         &format!("{at}.odds"),
      )?;
      let arrives = part(entry, "arrives");
      let mut after = NO_EXPRESSION;
      let mut arrive_odds = (NO_EXPRESSION, DEFAULT_OUT_OF);

      if !arrives.is_null() {
         let at = format!("{at}.arrives");
         check_keys(arrives, &["after", "odds"], &at)?;
         let owner = format!("{name} arrives after");
         after = self.value(part(arrives, "after"), &owner, &format!("{at}.after"))?;
         let owner = format!("{name} arrives odds");
         arrive_odds = self.odds(part(arrives, "odds"), &owner, &format!("{at}.odds"))?;
      }

      let changes = self.changes(part(entry, "changes"), name, &format!("{at}.changes"))?;
      let needs_arrival = MOMENTS
         .iter()
         .zip(&changes)
         .any(|(moment, rows)| matches!(*moment, "arrived" | "lost") && !rows.is_empty());

      if arrives.is_null() && needs_arrival {
         refuse!("{at}.changes: arrived and lost need the method's arrives");
      }

      let codes = self.source.texts.text(&label, &format!("{at}.label"))?;
      let requires = part(entry, "requires");
      let requires = self.value(requires, &format!("{name} requires"), &format!("{at}.requires"))?;
      let rest = self.value(
         part(entry, "rest"),
         &format!("{name} rest"),
         &format!("{at}.rest"),
      )?;
      Ok(Json::object([
         ("name", name.into()),
         ("label", label),
         ("label_text", codes),
         ("key", name_hash(&format!("{METHOD_KEY_PREFIX}{name}")).into()),
         ("list", known.list.into()),
         ("direction", DIRECTIONS[usize::from(known.is_incoming)].into()),
         ("check", check.into()),
         ("check_name", given_check.clone()),
         ("requires", requires.into()),
         ("odds", odds.into()),
         ("out_of", out_of.into()),
         ("fee", fee.into()),
         ("after", after.into()),
         ("arrive_odds", arrive_odds.0.into()),
         ("arrive_out_of", arrive_odds.1.into()),
         ("rest", rest.into()),
         ("changes", Json::array(changes)),
         ("flags", if arrives.is_null() { 0 } else { ARRIVES }.into()),
      ]))
   }
}

/// Refuses two names with one save key.
fn check_save_keys(entries: &[Json], key: &str, at: &str) -> Outcome<()> {
   let mut keys: Vec<i64> = entries.iter().map(|entry| number(entry, "key")).collect();
   keys.sort_unstable();

   if keys.windows(2).any(|pair| pair[0] == pair[1]) {
      refuse!("{at}.{key}: two names have the same save key; rename one");
   }

   Ok(())
}

/// Compiles the calls; `null` when there are none. Their expressions join those of the combinations.
pub fn compile_calls(
   source: &CombineSource<'_>,
   growth: &Growth,
   steps: &[Json],
   combinations: &mut Combinations,
   limits: &PlatformLimits,
   structure_at: &str,
) -> Outcome<Json> {
   let known = call_names(source.battle, structure_at)?;

   if known.lists.is_empty() {
      return Ok(Json::Null);
   }

   let calls = part(source.battle, CALLS_KEY);
   let at = format!("{structure_at}: {CALLS_KEY}");

   for (key, count, most) in [
      (LISTS_KEY, known.lists.len(), limits.call_lists),
      (METHODS_KEY, known.methods.len(), limits.call_methods),
   ] {
      if count as i64 > most {
         refuse!("{at}.{key}: {count} (at most {most} on this platform)");
      }
   }

   let record = match &combinations.scope {
      Some(scope) => scope.clone(),
      None => {
         let scope = Rc::new(requirement_scope(&growth.scope, &source.words));
         combinations.scope = Some(scope.clone());
         combinations.base = base_stages(growth);
         scope
      }
   };
   let slots = ScopeSlots {
      roles: &RECORDS,
      places: &[Some(0), Some(1)],
      least: 1,
   };
   let mut scope = CombineScope::new(&slots, growth, record, &source.words, &at)?;

   for name in CALL_PARTS {
      let highest = if name == CALL_PARTS[0] {
         U16_MAX
      } else {
         MAX_CAPACITY
      };
      scope.add(name, (0, highest))?;
   }

   let mut compiler = CallCompiler {
      source,
      steps,
      scope,
      combinations,
   };
   let mut lists = Vec::new();
   let mut contacts = 0;

   for (index, entry) in calls.entries(LISTS_KEY).iter().enumerate() {
      let list = compiler.list(entry, contacts, &format!("{at}.{LISTS_KEY}[{index}]"))?;
      contacts += number(&list, "capacity");
      lists.push(list);
   }

   if contacts > limits.contacts {
      refuse!(
         "{at}.{LISTS_KEY}: {contacts} contacts in all (at most {} on this platform)",
         limits.contacts
      );
   }

   let mut methods = Vec::new();

   for (index, (entry, known)) in calls.entries(METHODS_KEY).iter().zip(&known.methods).enumerate() {
      methods.push(compiler.method(entry, known, &format!("{at}.{METHODS_KEY}[{index}]"))?);
   }

   check_save_keys(&lists, LISTS_KEY, &at)?;
   check_save_keys(&methods, METHODS_KEY, &at)?;
   Ok(Json::object([
      ("lists", Json::Array(lists)),
      ("methods", Json::Array(methods)),
      ("scripts", known.scripts),
      ("contacts", contacts.into()),
      ("record_bytes", source.layout.bytes.into()),
   ]))
}

/// A list or method of the compiled calls, by name or number.
pub fn call_entry<'a>(calls: &'a Json, key: &str, which: &Json) -> Outcome<&'a Json> {
   let entries = calls.entries(key);
   let by_number = which
      .as_integer()
      .and_then(|index| entries.get(usize::try_from(index).ok()?));
   let by_name = || {
      entries
         .iter()
         .find(|entry| Some(name_of(entry)) == which.as_text())
   };

   match by_number.or_else(by_name) {
      Some(entry) => Ok(entry),
      None => refuse!(
         "{CALLS_KEY}.{key}: no {} ({})",
         repr(which),
         joined(names_of(entries), "none declared")
      ),
   }
}
