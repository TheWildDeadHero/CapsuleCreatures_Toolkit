//! The research of a bestiary: tasks whose counters events raise, the points of their steps, and the levels.

use std::collections::{BTreeSet, HashMap};

use indexmap::IndexMap;

use super::super::manifests::shown;
use super::checks::{are_distinct, check_keys, integer, joined, list_of, name_of};
use super::functions::Function;
use super::outline::Entry;
use super::parameters::Parameter;
use crate::error::Outcome;
use crate::json::{Json, JsonArray, repr_text};
use crate::refuse;

/// What raises a task's counter, in the engine's order.
pub const TASK_EVENTS: [&str; 6] = [
   "recruited",
   "defeated",
   "transformed",
   "form_changed",
   MOVE_EVENT,
   "seen",
];

/// The event whose tasks may name a move.
pub const MOVE_EVENT: &str = "move_used";

/// Most levels.
pub const MAX_LEVELS: usize = 255;

/// Most tasks.
const MAX_TASKS: usize = 254;

/// Most steps of a task.
const MAX_STEPS: usize = 255;

/// Most points of a step.
const MAX_STEP_POINTS: i64 = 0xFFFF;

/// Most points a level may need.
const MAX_LEVEL_POINTS: i64 = 0xFFFF_FFFF;

/// Most steps, and most entries of tasks, in all.
const MAX_RECORDS: usize = 0xFFFF;

const TASK_KEYS: &[&str] = &["counter", "entries", "event", "move", "name", "points", "steps"];

/// A task's step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
   /// The least value of the counter.
   pub least: i64,
   /// The points it gives.
   pub points: i64,
}

/// A research task.
#[derive(Clone, Debug)]
pub struct Task {
   /// Its name.
   pub name: String,
   /// Its place in [`TASK_EVENTS`].
   pub event: usize,
   /// The move it counts; none: every move.
   pub move_number: Option<usize>,
   /// The parameter it raises.
   pub counter: usize,
   /// That parameter's name.
   pub counter_name: String,
   /// Its steps, rising.
   pub steps: Vec<Step>,
   /// The entries it is one of, from 0; none: every entry.
   pub entries: Option<BTreeSet<usize>>,
}

impl Task {
   /// Whether it is one of an entry's tasks.
   pub fn is_of(&self, entry: usize) -> bool {
      self
         .entries
         .as_ref()
         .is_none_or(|entries| entries.contains(&entry))
   }

   /// The steps a counter's value has reached.
   pub fn reached(&self, value: i64) -> &[Step] {
      let count = self.steps.iter().take_while(|step| value >= step.least).count();
      &self.steps[..count]
   }
}

/// The research of a bestiary.
#[derive(Clone, Debug)]
pub struct Research {
   /// The function's name.
   pub name: String,
   /// The tasks.
   pub tasks: Vec<Task>,
   /// The points each level needs, rising.
   pub levels: Vec<i64>,
}

/// The values of an entry's counters by parameter; one that is missing is 0.
pub type CounterValues = HashMap<usize, i64>;

impl Research {
   /// The points an entry has. Without an entry, only the tasks of every entry count.
   pub fn points(&self, entry: Option<usize>, values: &CounterValues) -> i64 {
      let own = self.tasks.iter().filter(|task| match entry {
         Some(entry) => task.is_of(entry),
         None => task.entries.is_none(),
      });
      own.flat_map(|task| task.reached(values.get(&task.counter).copied().unwrap_or(0)))
         .map(|step| step.points)
         .sum()
   }

   /// The level some points reach.
   pub fn level(&self, points: i64) -> usize {
      self.levels.iter().filter(|needed| points >= **needed).count()
   }
}

/// What tasks refer to.
pub struct Known<'a> {
   /// The parameters.
   pub parameters: &'a [Parameter],
   /// The entries.
   pub entries: &'a [Entry],
   /// The battle's moves, when the game has a battle.
   pub moves: Option<&'a [String]>,
}

/// Compiles the research function.
pub fn compile(function: &Function, known: &Known<'_>, file: &str) -> Outcome<Research> {
   let at = format!("{file}: function {}", repr_text(&function.name));
   let empty = Json::Array(Vec::new());
   let message = format!(
      "{at}: tasks lists up to {MAX_TASKS} tasks, each {{\"name\", \"event\", \"counter\", \"steps\", \"points\"}}"
   );
   let given = function.given.given("tasks").unwrap_or(&empty);
   let mut names = Default::default();
   let entry_numbers: IndexMap<&str, usize> = known
      .entries
      .iter()
      .map(|entry| entry.key.as_str())
      .zip(0..)
      .collect();
   let mut tasks = Vec::new();

   for (i, task) in list_of(Some(given), 0, MAX_TASKS, &message)?.iter().enumerate() {
      let place = format!("{at} tasks[{i}]");
      check_keys(task, TASK_KEYS, &place)?;
      let name = name_of(task, "name", &place, &mut names)?;
      let place = format!("{at} task {}", repr_text(&name));
      tasks.push(compile_task(task, name, known, &entry_numbers, &place)?);
   }

   check_shared_counters(&tasks, known.entries, &at)?;

   if tasks.iter().map(|task| task.steps.len()).sum::<usize>() > MAX_RECORDS
      || tasks
         .iter()
         .filter_map(|task| task.entries.as_ref())
         .map(BTreeSet::len)
         .sum::<usize>()
         > MAX_RECORDS
   {
      refuse!("{at}: too many steps or task entries (at most {MAX_RECORDS} of each)");
   }

   let message = format!("{at}: levels lists the points of each research level (up to {MAX_LEVELS}), rising");
   let given = function.given.given("levels").unwrap_or(&empty);
   let given = list_of(Some(given), 0, MAX_LEVELS, &message)?.iter().enumerate();
   let levels = given
      .map(|(k, points)| integer(Some(points), 1, MAX_LEVEL_POINTS, &format!("{at} levels[{k}]")))
      .collect::<Outcome<Vec<i64>>>()?;

   if !levels.is_sorted_by(|a, b| a < b) {
      refuse!("{at}: levels must rise (each needs more points than the one before)");
   }

   Ok(Research {
      name: function.name.clone(),
      tasks,
      levels,
   })
}

fn compile_task(
   task: &Json,
   name: String,
   known: &Known<'_>,
   entry_numbers: &IndexMap<&str, usize>,
   at: &str,
) -> Outcome<Task> {
   let event = task.get("event");
   let Some(event) = TASK_EVENTS
      .iter()
      .position(|own| Some(*own) == event.and_then(Json::as_text))
   else {
      refuse!(
         "{at}: event is one of {}, got {}",
         TASK_EVENTS.join(", "),
         shown(event)
      );
   };
   let named = task.text("counter");
   let is_named = |parameter: &Parameter| parameter.is_counter() && Some(parameter.name.as_str()) == named;
   let Some(counter) = known.parameters.iter().position(is_named) else {
      let counters = known.parameters.iter().filter(|parameter| parameter.is_counter());
      refuse!(
         "{at}: counter names a save number parameter of the entry ({}), got {}",
         joined(
            counters.map(|parameter| &parameter.name),
            "the manifest declares none"
         ),
         shown(task.get("counter"))
      );
   };
   let counter_name = known.parameters[counter].name.clone();
   let move_number = match task.given("move") {
      None => None,
      Some(named) => Some(move_number(named, event, known.moves, at)?),
   };

   let message = format!("{at}: steps lists 1 to {MAX_STEPS} counter values, rising");
   let most = known.parameters[counter].highest;
   let given = list_of(task.get("steps"), 1, MAX_STEPS, &message)?
      .iter()
      .enumerate();
   let least = given
      .map(|(k, step)| {
         let place = format!(
            "{at} steps[{k}] (counter {} reaches {most})",
            repr_text(&counter_name)
         );
         integer(Some(step), 1, most, &place)
      })
      .collect::<Outcome<Vec<i64>>>()?;

   if !least.is_sorted_by(|a, b| a < b) {
      refuse!("{at}: steps must rise (each above the one before)");
   }

   let points = match task.get("points") {
      Some(Json::Array(points)) => {
         if points.len() != least.len() {
            refuse!(
               "{at}: points is a number or one number per step ({})",
               least.len()
            );
         }

         let points = points.iter().enumerate();
         points
            .map(|(k, points)| integer(Some(points), 0, MAX_STEP_POINTS, &format!("{at} points[{k}]")))
            .collect::<Outcome<Vec<i64>>>()?
      }
      points => vec![integer(points, 0, MAX_STEP_POINTS, &format!("{at} points"))?; least.len()],
   };
   let entries = match task.given("entries") {
      None => None,
      Some(keys) => Some(task_entries(keys, entry_numbers, at)?),
   };
   let steps = least.into_iter().zip(points);
   Ok(Task {
      name,
      event,
      move_number,
      counter,
      counter_name,
      steps: steps.map(|(least, points)| Step { least, points }).collect(),
      entries,
   })
}

fn move_number(named: &Json, event: usize, moves: Option<&[String]>, at: &str) -> Outcome<usize> {
   if TASK_EVENTS[event] != MOVE_EVENT {
      refuse!("{at}: move filters a {MOVE_EVENT} task only");
   }

   let Some(moves) = moves else {
      refuse!("{at}: move names a move of the battle manifest, but the project names none (\"battle\")");
   };

   match moves.iter().position(|own| Some(own.as_str()) == named.as_text()) {
      Some(number) => Ok(number),
      None => refuse!(
         "{at}: unknown move {} (not in the battle manifest)",
         shown(Some(named))
      ),
   }
}

fn task_entries(keys: &Json, numbers: &IndexMap<&str, usize>, at: &str) -> Outcome<BTreeSet<usize>> {
   let is_list = |keys: &&JsonArray| !keys.is_empty() && are_distinct(keys);
   let Some(keys) = keys.as_array().filter(is_list) else {
      refuse!("{at}: entries lists entry keys, each once (leave it out for every entry)");
   };
   let mut found = BTreeSet::new();

   for key in keys {
      match key.as_text().and_then(|key| numbers.get(key)) {
         Some(number) => found.insert(*number),
         None => refuse!("{at}: unknown entry {}", shown(Some(key))),
      };
   }

   Ok(found)
}

/// One event raises a counter once, so two tasks of an entry never share one.
fn check_shared_counters(tasks: &[Task], entries: &[Entry], at: &str) -> Outcome<()> {
   for (k, task) in tasks.iter().enumerate() {
      for other in tasks[k + 1..]
         .iter()
         .filter(|other| other.counter == task.counter)
      {
         if let Some(shared) = (0..entries.len()).find(|entry| task.is_of(*entry) && other.is_of(*entry)) {
            refuse!(
               "{at}: tasks {} and {} share the counter {} on entry {}; give each task its own counter",
               repr_text(&task.name),
               repr_text(&other.name),
               repr_text(&task.counter_name),
               repr_text(&entries[shared].key)
            );
         }
      }
   }

   Ok(())
}
