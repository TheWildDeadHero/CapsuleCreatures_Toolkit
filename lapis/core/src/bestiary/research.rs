//! Research: tasks whose counters events raise, whose steps give points, and the levels the points reach.

use super::reading::ItemKind;
use super::value_text::numbers;
use super::{Bestiary, Counters, RESEARCH_KIND, already, clean, insertion, listed};
use crate::compilers::bestiary::CompiledBestiary;
use crate::compilers::bestiary::research::CounterValues;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The name of a research function the page adds.
pub const DEFAULT_RESEARCH: &str = "research";

/// The research function's key of its tasks.
pub(super) const TASKS_KEY: &str = "tasks";

/// Its key of the points each level needs.
pub(super) const LEVELS_KEY: &str = "levels";

/// A task's key of the parameter that counts for it.
pub(super) const COUNTER_KEY: &str = "counter";

/// A new task.
#[derive(Clone, Debug, Default)]
pub struct NewTask {
   /// Its name.
   pub name: String,
   /// What raises its counter.
   pub event: String,
   /// The parameter that counts.
   pub counter: String,
   /// The counter's values that give points.
   pub steps: Vec<Json>,
   /// The points: one number for every step, or a list.
   pub points: Json,
   /// The only move that counts.
   pub counted_move: Option<String>,
   /// The only entries that have the task.
   pub entries: Option<Vec<String>>,
}

/// Changes of a task.
#[derive(Clone, Debug, Default)]
pub struct TaskChange {
   /// Its new name.
   pub name: Option<String>,
   /// What raises its counter.
   pub event: Option<String>,
   /// The parameter that counts.
   pub counter: Option<String>,
   /// The counter's values that give points.
   pub steps: Option<Vec<Json>>,
   /// The points.
   pub points: Option<Json>,
   /// The only move that counts; every move when it is empty.
   pub counted_move: Option<String>,
   /// The only entries that have the task; every entry when none are listed.
   pub entries: Option<Vec<String>>,
}

/// A task of an entry at some values of its counters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskProgress {
   /// The task.
   pub task: String,
   /// Its counter.
   pub counter: String,
   /// The counter's value.
   pub value: i64,
   /// The steps it has reached.
   pub reached: usize,
   /// How many steps there are.
   pub steps: usize,
   /// The points they give.
   pub points: i64,
}

/// An entry's research at some values of its counters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResearchView {
   /// The entry's tasks.
   pub tasks: Vec<TaskProgress>,
   /// Its points.
   pub points: i64,
   /// Its level.
   pub level: usize,
   /// The points each level needs.
   pub levels: Vec<i64>,
}

/// Whole numbers typed as "1, 2, 5".
pub fn parse_numbers(text: &str, what: &str) -> Outcome<Vec<Json>> {
   numbers(text, what)
}

/// A task's points: "10" for every step, or "10, 20".
pub fn parse_points(text: &str) -> Outcome<Json> {
   let mut points = numbers(text, "points")?;

   match points.len() {
      0 => refuse!("points: a number, or one number per step"),
      1 => Ok(points.remove(0)),
      _ => Ok(Json::Array(points)),
   }
}

/// A number or a list of them as it is typed.
pub fn format_numbers(value: Option<&Json>) -> String {
   match value {
      None | Some(Json::Null) => String::new(),
      Some(Json::Array(numbers)) => numbers.iter().map(plain).collect::<Vec<_>>().join(", "),
      Some(number) => plain(number),
   }
}

/// The tasks of every research function.
pub(super) fn tasks_mut(data: &mut Json) -> impl Iterator<Item = &mut Json> {
   let functions = data.list_mut("functions").into_iter().flatten();
   functions
      .filter(|function| function.text("kind") == Some(RESEARCH_KIND))
      .filter_map(|function| function.list_mut(TASKS_KEY))
      .flatten()
}

/// Counters by their parameters' numbers.
pub(super) fn counter_values(compiled: &CompiledBestiary, given: &Counters) -> Outcome<CounterValues> {
   let number = |name: &String| compiled.parameters.iter().position(|own| own.name == *name);
   let mut unknown: Vec<String> = given
      .iter()
      .filter(|(name, _)| number(name).is_none())
      .map(|(name, _)| name.clone())
      .collect();
   unknown.sort();
   unknown.dedup();

   if !unknown.is_empty() {
      let shown: Vec<String> = unknown.iter().map(|name| repr_text(name)).collect();
      refuse!("no parameter {}", shown.join(", "));
   }

   Ok(given
      .iter()
      .filter_map(|(name, value)| Some((number(name)?, *value)))
      .collect())
}

impl Bestiary {
   /// The research tasks.
   pub fn tasks(&self) -> Vec<Json> {
      let function = self.function(RESEARCH_KIND).unwrap_or_default();
      function.entries(TASKS_KEY).to_vec()
   }

   /// The names of the research tasks.
   pub fn task_names(&self) -> Vec<String> {
      self
         .tasks()
         .iter()
         .map(|task| task.get("name").map_or("None".to_string(), plain))
         .collect()
   }

   /// A research task.
   pub fn task(&self, name: &str) -> Outcome<Json> {
      let tasks = self.tasks();
      match tasks.into_iter().find(|task| task.text("name") == Some(name)) {
         Some(task) => Ok(task),
         None => refuse!(
            "no research task {} (tasks: {})",
            repr_text(name),
            listed(&self.task_names())
         ),
      }
   }

   /// The points each level needs.
   pub fn research_levels(&self) -> Vec<Json> {
      let function = self.function(RESEARCH_KIND).unwrap_or_default();
      function.entries(LEVELS_KEY).to_vec()
   }

   fn needed_research(&self) -> Outcome<String> {
      self.function_name(RESEARCH_KIND).ok_or_else(|| {
         StudioError::new(
            "the bestiary declares no research function (`bestiary PROJECT function add research --kind research`)",
         )
      })
   }

   fn change_tasks<T>(&self, label: &str, change: impl FnOnce(&mut Vec<Json>) -> T) -> Outcome<T> {
      let research = self.needed_research()?;
      self.change(label, |data| {
         // By its kind: a damaged file can leave the name out.
         let functions = data.list_or_new(ItemKind::Function.list());
         let is_research = |function: &&mut Json| function.text("kind") == Some(RESEARCH_KIND);

         match functions.iter_mut().find(is_research) {
            Some(function) => Ok(change(function.list_or_new(TASKS_KEY))),
            None => refuse!("no function {}", repr_text(&research)),
         }
      })
   }

   /// Adds a research task. Gives its place.
   pub fn add_task(&self, new: NewTask, at: Option<i64>) -> Outcome<usize> {
      self.needed_research()?;
      let name = clean(&new.name, "task")?;

      if self.task_names().contains(&name) {
         return already("a research task", &name);
      }

      let mut task = Json::object([
         ("name", name.as_str().into()),
         ("event", new.event.into()),
         (COUNTER_KEY, new.counter.into()),
         ("steps", new.steps.into()),
         ("points", new.points),
      ]);

      if let Some(counted) = new.counted_move.filter(|counted| !counted.is_empty()) {
         task.set("move", counted);
      }

      if let Some(entries) = new.entries.filter(|entries| !entries.is_empty()) {
         task.set("entries", Json::array(entries));
      }

      self.change_tasks(&format!("Add research task {name}"), |tasks| {
         let at = insertion(tasks.len(), at);
         tasks.insert(at, task);
         at
      })
   }

   /// Removes a research task; its counter stays.
   pub fn remove_task(&self, name: &str) -> Outcome<()> {
      self.needed_research()?;
      self.task(name)?;
      self.change_tasks(&format!("Remove research task {name}"), |tasks| {
         tasks.retain(|task| task.text("name") != Some(name));
      })
   }

   /// Changes a research task.
   pub fn set_task(&self, name: &str, change: TaskChange) -> Outcome<()> {
      self.task(name)?;
      let new = change.name.as_deref().map(|new| clean(new, "task")).transpose()?;

      if let Some(new) = new.as_deref().filter(|new| *new != name)
         && self.task_names().iter().any(|own| own == new)
      {
         return already("a research task", new);
      }

      self.change_tasks(&format!("Research task {name}"), |tasks| {
         let Some(task) = tasks.iter_mut().find(|task| task.text("name") == Some(name)) else {
            return;
         };
         let texts = [
            ("name", new),
            ("event", change.event),
            (COUNTER_KEY, change.counter),
         ];

         for (key, value) in texts {
            if let Some(value) = value {
               task.set(key, value);
            }
         }

         if let Some(steps) = change.steps {
            task.set("steps", steps);
         }

         if let Some(points) = change.points {
            task.set("points", points);
         }

         match change.counted_move {
            Some(counted) if counted.is_empty() => {
               task.remove("move");
            }
            Some(counted) => task.set("move", counted),
            None => {}
         }

         match change.entries {
            Some(entries) if entries.is_empty() => {
               task.remove("entries");
            }
            Some(entries) => task.set("entries", Json::array(entries)),
            None => {}
         }
      })
   }

   /// Moves a research task up or down. Gives its place.
   pub fn move_task(&self, name: &str, by: i64) -> Outcome<usize> {
      self.needed_research()?;
      self.task(name)?;
      let names = self.task_names();
      let at = names.iter().position(|own| own == name).unwrap_or(0);
      let to = usize::try_from(at as i64 + by).unwrap_or(0).min(names.len() - 1);

      if to != at {
         self.change_tasks(&format!("Move research task {name}"), |tasks| {
            let task = tasks.remove(at);
            tasks.insert(to, task);
         })?;
      }

      Ok(to)
   }

   /// Sets the points each level needs, rising.
   pub fn set_levels(&self, levels: Vec<Json>) -> Outcome<()> {
      let research = self.needed_research()?;
      self.change("Research levels", |data| {
         ItemKind::Function.item(data, &research)?.set(LEVELS_KEY, levels);
         Ok(())
      })
   }

   /// An entry's research at some values of its counters; nothing when the bestiary does not compile or has no
   /// research.
   pub fn research_preview(&self, key: &str, counters: &Counters) -> Outcome<Option<ResearchView>> {
      let Ok(compiled) = self.compile() else {
         return Ok(None);
      };
      let Some(research) = &compiled.research else {
         return Ok(None);
      };
      let entry = self.entry_place(key)?;
      let values = counter_values(&compiled, counters)?;
      let own = research.tasks.iter().filter(|task| task.is_of(entry));
      let tasks = own.map(|task| {
         let value = values.get(&task.counter).copied().unwrap_or(0);
         let reached = task.reached(value);
         TaskProgress {
            task: task.name.clone(),
            counter: task.counter_name.clone(),
            value,
            reached: reached.len(),
            steps: task.steps.len(),
            points: reached.iter().map(|step| step.points).sum(),
         }
      });
      let points = research.points(Some(entry), &values);
      Ok(Some(ResearchView {
         tasks: tasks.collect(),
         points,
         level: research.level(points),
         levels: research.levels.clone(),
      }))
   }
}
