//! What the scripts of a game compile to.

use std::collections::HashSet;

use super::battle_data::CALL_EVENTS;
use super::implicit::ESCAPE;

/// The code of a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeSpan {
   /// Where it starts.
   pub start: usize,
   /// Its bytes.
   pub length: usize,
   /// Whether it waits.
   pub waits: bool,
}

/// How a variable is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredVariable {
   /// Its lowest value.
   pub lowest: i64,
   /// Its highest value.
   pub highest: i64,
   /// Its place among the variables of its lifetime.
   pub offset: i64,
   /// Its lifetime's place among the lifetimes.
   pub lifetime: usize,
   /// Its bytes.
   pub width: i64,
}

/// The scripts of a map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankMap {
   /// The map's key.
   pub key: u32,
   /// Its first trigger.
   pub first: usize,
   /// Its triggers.
   pub count: usize,
   /// Its name.
   pub name: String,
}

/// When a script of a map runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BankTrigger {
   /// The script.
   pub script: i64,
   /// The script of its condition, or the number for none.
   pub condition: usize,
   /// The first flag or variable its condition reads.
   pub first_read: usize,
   /// How many it reads.
   pub reads: usize,
   /// Its kind.
   pub kind: u8,
}

/// What a placeholder is replaced by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BankPlaceholder {
   /// The kind's place among the kinds.
   pub kind: usize,
   /// A name's room, or the party slot of a record's role.
   pub parameter: i64,
   /// The variable or the role.
   pub index: i64,
   /// Where its text stands, or how many text codes a role prints.
   pub text: usize,
}

/// A timed effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BankFieldEffect {
   /// Where its label stands.
   pub label: usize,
   /// The variable that counts it.
   pub variable: i64,
   /// The script of its end.
   pub script: i64,
   /// Its unit.
   pub unit: usize,
   /// What a second start does.
   pub stack: usize,
   /// Whether it goes on after a defeat.
   pub persists: bool,
}

/// An effect of steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankStepEffect {
   /// Where its label stands.
   pub label: usize,
   /// The variable that counts the steps.
   pub variable: i64,
   /// The steps between two runs.
   pub every: i64,
   /// The script it runs.
   pub script: i64,
   /// The damage rule.
   pub damage: usize,
   /// The messages by moment.
   pub messages: Vec<u8>,
   /// Its name.
   pub name: String,
}

/// Something the party can do in the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankFieldAction {
   /// Where its label stands.
   pub label: usize,
   /// The script it runs.
   pub script: i64,
   /// The kind of its target.
   pub target: usize,
   /// The target's number.
   pub target_index: usize,
   /// Whether it asks first.
   pub asks: bool,
   /// Its name.
   pub name: String,
}

/// A flag or variable the battle reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankReference {
   /// Its number.
   pub id: i64,
   /// Whether it is a flag.
   pub is_flag: bool,
   /// Its name.
   pub name: String,
}

/// A place to fly to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankFlightPoint {
   /// Where its label stands.
   pub label: usize,
   /// The map's key.
   pub map: u32,
   /// The cell.
   pub cell: (i64, i64),
   /// The flag of a visit.
   pub flag: i64,
   /// The way the player faces.
   pub facing: usize,
   /// Its name.
   pub name: String,
}

/// What the contacts' events run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BankCalls {
   /// The script of each event.
   pub scripts: [i64; CALL_EVENTS.len()],
   /// The variable of the call method.
   pub method: i64,
   /// The variable of the contact.
   pub contact: i64,
}

/// Everything the scripts of a game compile to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bank {
   /// The code of all scripts; the same code stands there once.
   pub code: Vec<u8>,
   /// The scripts, then the triggers' conditions.
   pub scripts: Vec<CodeSpan>,
   /// Their names.
   pub names: Vec<String>,
   /// How many are scripts of the sources.
   pub script_count: usize,
   /// The texts in the scripts.
   pub text: Vec<u8>,
   /// The first flag of each lifetime, then how many flags there are.
   pub first_flags: Vec<usize>,
   /// The bytes of the flags of each lifetime.
   pub flag_bytes: Vec<i64>,
   /// The bytes of the variables of each lifetime.
   pub variable_bytes: Vec<i64>,
   /// The variables.
   pub variables: Vec<StoredVariable>,
   /// The variables' names.
   pub variable_names: Vec<String>,
   /// The flags' names, in the order of their numbers.
   pub flag_names: Vec<String>,
   /// The maps with scripts, sorted by key.
   pub maps: Vec<BankMap>,
   /// Their triggers.
   pub triggers: Vec<BankTrigger>,
   /// The flags and variables the triggers' conditions read.
   pub reads: Vec<i64>,
   /// The depth of the call stack.
   pub stack_depth: i64,
   /// The functions of the game.
   pub natives: Vec<String>,
   /// The scripts that wait, or reach one that does.
   pub waiting: HashSet<String>,
   /// The scripts that use self switches, or reach one that does.
   pub uses_self: HashSet<String>,
   /// The placeholders.
   pub placeholders: Vec<BankPlaceholder>,
   /// Their names.
   pub placeholder_names: Vec<String>,
   /// The bytes of the names the game fills in.
   pub name_bytes: i64,
   /// The timed effects.
   pub field_effects: Vec<BankFieldEffect>,
   /// The field actions.
   pub field_actions: Vec<BankFieldAction>,
   /// The flags and variables the battle's expressions read.
   pub references: Vec<BankReference>,
   /// The flight points.
   pub flight_points: Vec<BankFlightPoint>,
   /// The variable of a field action's member.
   pub action_member: i64,
   /// The variables of the escape point.
   pub escape: [i64; ESCAPE.len()],
   /// The variable of the darkness.
   pub darkness: i64,
   /// The step effects.
   pub step_effects: Vec<BankStepEffect>,
   /// The variables of a step effect's member and of what it did.
   pub step_state: (i64, i64),
   /// The script that runs when an egg hatches and the variable of its member.
   pub hatch: Option<(i64, i64)>,
   /// The contacts.
   pub calls: Option<BankCalls>,
}
