//! The Research tab: tasks whose counters the engine raises on events, the points their steps give, the levels the
//! points reach, and a preview of an entry's research.

use super::reveal::parse_counters;
use super::source::{Part, Source, joined_names, keep_or_first, text_of};
use crate::bestiary::{
   Bestiary, DEFAULT_RESEARCH, NewTask, RESEARCH_KIND, TASK_EVENTS, TaskChange, format_numbers,
   parse_numbers, parse_points, split_names,
};
use crate::error::Outcome;
use crate::json::Json;
use crate::python_text::stripped;
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::worlds::{buttons, choice_of};

const TASKS_TEXT: &str = "Tasks (an event raises the entry's counter; each step reached gives its points)";
const NO_FUNCTION: &str = "The bestiary declares no research function (Add research function).";
const ALL_COUNTED: &str = "every counter has a task (declare a save number parameter for it: Parameters tab)";
const COUNTERS_HINT: &str = "COUNTER=N, ...";

/// The move field's word for every move.
const ANY_MOVE: &str = "(any move)";

/// A new task: its name (a number follows when it is taken), its step and the points of that.
const NEW_TASK: &str = "task";
const FIRST_NUMBER: usize = 2;
const NEW_STEP: i64 = 1;
const NEW_POINTS: i64 = 10;

/// The Research tab.
#[derive(Default)]
pub struct Research {
   /// The chosen task.
   chosen: String,
   /// The form.
   form: TaskForm,
   levels: String,
   /// The task and the revision the form was filled from.
   filled: Option<(String, u64)>,
   entry: String,
   counters: String,
}

/// A task's settings as text.
#[derive(Default)]
struct TaskForm {
   name: String,
   event: String,
   counter: String,
   steps: String,
   points: String,
   counted_move: String,
   entries: String,
}

impl TaskForm {
   fn of(task: &Json) -> Self {
      let counted_move = text_of(task, "move");
      Self {
         name: text_of(task, "name"),
         event: text_of(task, "event"),
         counter: text_of(task, "counter"),
         steps: format_numbers(task.get("steps")),
         points: format_numbers(task.get("points")),
         counted_move: if counted_move.is_empty() {
            ANY_MOVE.to_string()
         } else {
            counted_move
         },
         entries: joined_names(task, "entries"),
      }
   }

   fn change(&self) -> Outcome<TaskChange> {
      let given = |text: &str| Some(text.to_string()).filter(|text| !text.is_empty());
      let counted_move = stripped(&self.counted_move);
      let is_any = counted_move == ANY_MOVE;
      Ok(TaskChange {
         name: given(stripped(&self.name)),
         event: given(&self.event),
         counter: given(&self.counter),
         steps: Some(parse_numbers(&self.steps, "steps")?),
         points: Some(parse_points(&self.points)?),
         counted_move: Some(if is_any { "" } else { counted_move }.to_string()),
         entries: Some(split_names(&self.entries)),
      })
   }

   fn field(&mut self, id: &str) -> Option<&mut String> {
      Some(match id {
         "task_name" => &mut self.name,
         "event" => &mut self.event,
         "counter" => &mut self.counter,
         "steps" => &mut self.steps,
         "points" => &mut self.points,
         "move" => &mut self.counted_move,
         "task_entries" => &mut self.entries,
         _ => return None,
      })
   }
}

impl Research {
   fn on_chosen(
      &self,
      source: &mut Source,
      action: &str,
      label: &str,
      change: impl FnOnce(&Bestiary, &str) -> Outcome<()>,
   ) -> bool {
      if self.chosen.is_empty() {
         source.explain(action, "task");
         return false;
      }

      source
         .run(label, |bestiary| change(bestiary, &self.chosen))
         .is_some()
   }

   fn apply(&mut self, source: &mut Source) {
      if self.chosen.is_empty() {
         source.explain("Research task", "task");
         return;
      }

      let Some(change) = source.typed("Research task", self.form.change()) else {
         return;
      };
      let name = change.name.clone();

      if self.on_chosen(source, "Research task", "Research task", |bestiary, task| {
         bestiary.set_task(task, change)
      }) && let Some(name) = name
      {
         self.chosen = name;
      }
   }

   /// Adds a task for the foes seen, on the first counter no task has, with one step.
   fn add(&mut self, source: &mut Source) {
      let Some(bestiary) = source.bestiary().cloned() else {
         return;
      };

      if bestiary.function(RESEARCH_KIND).is_none() {
         source.desk.say(format!("Add task: {NO_FUNCTION}"));
         return;
      }

      let tasks = bestiary.tasks();
      let is_free = |counter: &String| tasks.iter().all(|task| text_of(task, "counter") != *counter);
      let Some(counter) = bestiary.counters().into_iter().find(is_free) else {
         source.desk.say(format!("Add task: {ALL_COUNTED}"));
         return;
      };
      let taken = bestiary.task_names();
      let numbered = (FIRST_NUMBER..).map(|number| format!("{NEW_TASK}{number}"));
      let name = std::iter::once(NEW_TASK.to_string())
         .chain(numbered)
         .find(|name| !taken.contains(name))
         .unwrap_or_default();
      let task = NewTask {
         name: name.clone(),
         event: TASK_EVENTS[TASK_EVENTS.len() - 1].to_string(),
         counter,
         steps: vec![NEW_STEP.into()],
         points: NEW_POINTS.into(),
         ..NewTask::default()
      };

      if source
         .run("Add research task", |bestiary| bestiary.add_task(task, None))
         .is_some()
      {
         self.chosen = name;
      }
   }

   fn preview(&self, bestiary: &Bestiary) -> String {
      if self.entry.is_empty() {
         return String::new();
      }

      let view = parse_counters(&self.counters)
         .and_then(|counters| bestiary.research_preview(&self.entry, &counters));

      match view {
         Ok(Some(view)) => {
            let line = |task: &crate::bestiary::TaskProgress| {
               format!(
                  "{}: {} {}, steps {} of {}, {} points",
                  task.task, task.counter, task.value, task.reached, task.steps, task.points
               )
            };
            let mut lines: Vec<String> = view.tasks.iter().map(line).collect();

            if lines.is_empty() {
               lines.push("No task is the entry's.".to_string());
            }

            lines.push(format!(
               "{} points: level {} of {}",
               view.points,
               view.level,
               view.levels.len()
            ));
            lines.join("\n")
         }
         Ok(None) => format!(
            "Not computed: {}",
            bestiary
               .error()
               .unwrap_or_else(|| "no research function".to_string())
         ),
         Err(problem) => problem.to_string(),
      }
   }

   fn tasks(&self, bestiary: &Bestiary) -> Element {
      let row = |(number, task): (usize, &Json)| {
         let name = text_of(task, "name");
         let cells = [
            number.to_string(),
            name.clone(),
            text_of(task, "event"),
            text_of(task, "counter"),
            format_numbers(task.get("steps")),
            format_numbers(task.get("points")),
            text_of(task, "move"),
            joined_names(task, "entries"),
         ];
         Row::new(name, cells)
      };
      let titles = [
         "#", "Task", "Event", "Counter", "Steps", "Points", "Move", "Entries",
      ];
      let rows = (1..).zip(&bestiary.tasks()).map(row).collect();
      let columns = titles.map(|title| (title, CellForm::Text));
      let mut list = vec![
         Element::text("tasks_label", TASKS_TEXT),
         Element::table("tasks", &self.chosen, columns, rows).growing(),
         buttons(
            "task_buttons",
            [
               (
                  "add",
                  "Add task",
                  "A task counting foes seen, on the first counter",
               ),
               ("remove", "Remove", "Its counter stays"),
               ("up", "Up", ""),
               ("down", "Down", ""),
            ],
         ),
         Element::line("levels", "Levels", &self.levels)
            .with_hint("points of level 1, 2, ... rising (a, b, c)"),
         buttons(
            "level_buttons",
            [("set_levels", "Apply levels", "Store the points each level needs")],
         ),
      ];

      if bestiary.function(RESEARCH_KIND).is_none() {
         list.push(Element::button(
            "add_function",
            "Add research function",
            "Tasks whose counters the engine raises on events, and research levels",
         ));
      }

      Element::group(Kind::Column, "task_list", list).growing()
   }

   fn detail(&self, source: &Source, bestiary: &Bestiary) -> Element {
      let form = &self.form;
      let moves = std::iter::once(ANY_MOVE).chain(source.moves().iter().map(String::as_str));
      let has_function = bestiary.function(RESEARCH_KIND).is_some();
      let detail = vec![
         Element::text("task_label", "The chosen task"),
         Element::line("task_name", "Name", &form.name),
         choice_of("event", "Event", &form.event, TASK_EVENTS),
         choice_of("counter", "Counter", &form.counter, bestiary.counters()),
         Element::line("steps", "Steps", &form.steps).with_hint("the counter's values, rising (a, b)"),
         Element::line("points", "Points", &form.points)
            .with_hint("a number for every step, or one per step"),
         Element::line("move", "Move", &form.counted_move).suggesting(moves),
         Element::line("task_entries", "Entries", &form.entries).with_hint("every entry (or a, b)"),
         buttons("apply_row", [("apply", "Apply", "Store the task's settings")]),
         choice_of(
            "preview_entry",
            "Preview: entry",
            &self.entry,
            bestiary.entry_keys(),
         ),
         Element::line("counters", "Counters", &self.counters).with_hint(COUNTERS_HINT),
         Element::text("preview", self.preview(bestiary)),
         Element::text("note", if has_function { "" } else { NO_FUNCTION }),
      ];
      Element::group(Kind::Scroll, "task_detail", detail).growing()
   }
}

impl Part for Research {
   fn id(&self) -> &'static str {
      "research"
   }

   fn title(&self) -> &'static str {
      "Research"
   }

   fn form(&self, source: &Source, bestiary: &Bestiary) -> Element {
      Element::group(
         Kind::Split,
         "research_page",
         vec![self.tasks(bestiary), self.detail(source, bestiary)],
      )
   }

   fn input(&mut self, source: &mut Source, id: &str, input: Input) {
      match (id, input.text()) {
         ("tasks", Some(task)) => self.chosen = task.to_string(),
         ("levels", Some(levels)) => self.levels = levels.to_string(),
         ("preview_entry", Some(entry)) => self.entry = entry.to_string(),
         ("counters", Some(counters)) => self.counters = counters.to_string(),
         ("add", _) => self.add(source),
         ("apply", _) => self.apply(source),
         ("remove", _) => {
            self.on_chosen(source, "Remove task", "Remove research task", |bestiary, task| {
               bestiary.remove_task(task)
            });
         }
         ("up" | "down", _) => {
            let by = if id == "up" { -1 } else { 1 };
            self.on_chosen(source, "Move task", "Move research task", |bestiary, task| {
               bestiary.move_task(task, by).map(drop)
            });
         }
         ("set_levels", _) => {
            if let Some(levels) = source.typed("Research levels", parse_numbers(&self.levels, "levels")) {
               source.run("Research levels", |bestiary| bestiary.set_levels(levels));
            }
         }
         ("add_function", _) => {
            source.run("Add research function", |bestiary| {
               bestiary.add_function(DEFAULT_RESEARCH, RESEARCH_KIND)
            });
         }
         (_, Some(text)) => {
            if let Some(field) = self.form.field(id) {
               *field = text.to_string();
            }
         }
         _ => {}
      }
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      keep_or_first(&mut self.chosen, &bestiary.task_names());
      keep_or_first(&mut self.entry, &bestiary.entry_keys());
      let now = Some((self.chosen.clone(), bestiary.document().edits()));

      if self.filled != now {
         self.form = TaskForm::of(&bestiary.task(&self.chosen).unwrap_or_default());
         let levels = Json::Array(bestiary.research_levels());
         self.levels = format_numbers(Some(&levels));
         self.filled = now;
      }
   }
}
