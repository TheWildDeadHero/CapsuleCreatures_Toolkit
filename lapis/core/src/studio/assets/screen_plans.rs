//! The Screen plans tab: what a screen puts into which memory, how it fades in and out, and how it is left.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, picture};
use super::playback::FrameBar;
use super::session::AssetSession;
use crate::assets::palette_png::file_problem;
use crate::compilers::manifest_paths::resolved;
use crate::documents::{Document, DocumentRef};
use crate::error::Outcome;
use crate::json::{self, Json, format_flat, plain};
use crate::python_text::stripped;
use crate::screens::graphics;
use crate::screens::plan::display::{ViewOptions, render};
use crate::screens::plan::export::export_header;
use crate::screens::plan::fades::{
   self, EXIT_CALLS, FULL, FadeMoment, PRESETS, TRANSITIONS, exit_frames, exit_of, fade_at, fade_frames,
   fade_of, fade_style,
};
use crate::screens::plan::fields::{Field, FieldKind, Item, Section, items};
use crate::screens::plan::memory::{memory_lines, window_storage, windows_storage};
use crate::screens::plan::problems::{Problem, Severity, check};
use crate::screens::plan::{self as plans, MODES, PLAN_SCHEMA};
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::{Answer, Ask, AskKind};

mod form;

/// Screen pixels per pixel of the preview.
const PREVIEW_ZOOM: usize = 2;

/// Widths the plan's lists and the preview start with, in pixels.
const PLAN_WIDTH: i32 = 380;
const PREVIEW_WIDTH: i32 = 520;

const NO_FADE: &str = "(no transition)";
const NO_ASSET: &str = "(none)";

const PLAN_PATTERNS: [&str; 1] = ["*.screen.json"];
const HEADER_PATTERNS: [&str; 1] = ["*.h"];

/// The schema of the manifest a plan names.
const MANIFEST_SCHEMA: &str = "capsule.assets/1";

/// The bar that goes through a transition.
const CALLS: &str = "calls";

const NEW: &str = "plan.new";
const OPEN: &str = "plan.open";
const EXPORT: &str = "plan.export";

/// What is known about the plan as it is now.
#[derive(Default)]
struct Report {
   problems: Vec<String>,
   memory: String,
   exit: String,
}

/// The Screen plans tab.
pub struct ScreenPlansPanel {
   desk: Desk,
   files: Vec<PathBuf>,
   plan: Option<DocumentRef>,
   /// The manifest the plan names, when it is another one than the page's.
   other: Option<DocumentRef>,
   section: Section,
   index: Option<usize>,
   with_later: bool,
   has_guides: bool,
   fade: Option<&'static str>,
   bar: FrameBar,
   /// The transition's calls.
   calls: usize,
   call_text: String,
   report: Report,
}

/// The key of a list or an item in the tree.
fn tree_key(section: Section, index: Option<usize>) -> String {
   match index {
      Some(index) => format!("{}:{index}", section.key()),
      None => section.key().to_string(),
   }
}

/// The steps written with commas or spaces between them.
fn steps_in(text: &str) -> Vec<String> {
   text
      .replace(',', " ")
      .split_whitespace()
      .map(str::to_string)
      .collect()
}

impl ScreenPlansPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         files: Vec::new(),
         plan: None,
         other: None,
         section: Section::Layers,
         index: None,
         with_later: false,
         has_guides: false,
         fade: None,
         bar: FrameBar::default(),
         calls: 0,
         call_text: String::new(),
         report: Report::default(),
      }
   }

   // -- the plan -----------------------------------------------------------------------------------------------------

   fn open(&mut self, path: &Path) {
      let session = Rc::clone(&self.desk.session);

      match session.open_other(path, PLAN_SCHEMA, plans::open) {
         Ok(plan) => self.set_plan(plan),
         Err(problem) => self.desk.say(problem.message()),
      }
   }

   fn set_plan(&mut self, plan: DocumentRef) {
      self.plan = Some(plan);
      (self.section, self.index) = (Section::Layers, None);
   }

   fn create(&mut self, name: &str) {
      let session = Rc::clone(&self.desk.session);
      let made = plans::create(&session.document, name);

      match made {
         Ok(plan) => {
            let path = plan.path().to_path_buf();
            self.open(&path);
         }
         Err(problem) => self.desk.say(problem.message()),
      }
   }

   fn export(&mut self, path: &Path) {
      let Some(plan) = self.plan.clone() else {
         return;
      };
      let source = plan.path().file_name().unwrap_or_default().to_string_lossy();
      let header = export_header(&plan.data(), &source);
      let written =
         header.and_then(|text| std::fs::write(path, text).map_err(|problem| file_problem(&problem, path)));

      if let Err(problem) = written {
         self.desk.say(problem.message());
         return;
      }

      let left = match self.manifest() {
         Some(manifest) => check(&plan.data(), Some(&manifest), false).map_or(0, |problems| problems.len()),
         None => 0,
      };
      let left = match left {
         0 => String::new(),
         left => format!(" ({left} problem(s) remain: see Problems)"),
      };
      self.desk.say(format!("Wrote {}{left}", path.display()));
   }

   /// The manifest the plan names; nothing when it cannot be read.
   fn manifest(&self) -> Option<DocumentRef> {
      let own = &self.desk.session.document;
      let named = self.plan.as_ref().map(|plan| plans::manifest_path(plan));

      if named.is_none_or(|path| path == resolved(own.path())) {
         return Some(Rc::clone(own));
      }

      self.other.clone()
   }

   fn follow_manifest(&mut self) {
      let path = self.plan.as_ref().map(|plan| plans::manifest_path(plan));
      let own = resolved(self.desk.session.document.path());
      let is_open = |other: &DocumentRef| Some(resolved(other.path())) == path;

      if path.as_ref().is_none_or(|path| *path == own) {
         self.other = None;
      } else if !self.other.as_ref().is_some_and(is_open) {
         self.other = path.and_then(|path| Document::open(&path, MANIFEST_SCHEMA).ok());
      }
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn edit<T>(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<T>) -> Option<T> {
      let plan = self.plan.clone()?;
      self.desk.edit_in(label, &plan, change)
   }

   fn add(&mut self) {
      let section = self.section;
      let label = format!("Add {}", section.key());

      if let Some(place) = self.edit(&label, |plan| plans::add_item(plan, section, None, Vec::new())) {
         self.index = Some(place);
      }
   }

   fn change_item(&mut self, id: &str) {
      let (section, Some(index)) = (self.section, self.index) else {
         return;
      };
      let place = index as i64;
      let key = section.key();

      if id == "remove" {
         self.index = None;
         self.edit(&format!("Remove {key}"), |plan| {
            plans::remove_item(plan, section, place)
         });
         return;
      }

      let by = if id == "up" { -1 } else { 1 };
      let moved = self.edit(&format!("Move {key}"), |plan| {
         plans::move_item(plan, section, place, by)
      });
      self.index = moved.map_or(Some(index), |place| usize::try_from(place).ok());
   }

   fn set_field(&mut self, key: &str, input: &Input) {
      let (section, Some(index)) = (self.section, self.index) else {
         return;
      };
      let Ok(field) = section.field(key) else {
         return;
      };
      let text = input.text().unwrap_or_default();
      let value: Json = match field.kind {
         FieldKind::Number { .. } => match input.number() {
            Some(number) => number.into(),
            None => return,
         },
         FieldKind::Switch { .. } => input.flag().into(),
         FieldKind::Name { .. } => stripped(text).into(),
         _ => text.into(),
      };
      let label = format!("Set {} {key}", section.key());
      self.edit(&label, |plan| {
         plans::set_item(plan, section, index as i64, &[(key.to_string(), value)])
      });
   }

   fn set_transition(&mut self, moment: &str, text: &str) {
      let text = stripped(text);
      let value = if text.starts_with('{') {
         match json::parse(text) {
            Ok(value) => value,
            Err(problem) => {
               self.desk.say(format!("{moment}: {}", problem.message()));
               return;
            }
         }
      } else {
         text.into()
      };
      self.edit(&format!("Transition {moment}"), |plan| {
         fades::set_transition(plan, moment, value)
      });
   }

   fn set_exit(&mut self, call: Option<&str>, next: Option<&str>) {
      let Some(plan) = &self.plan else {
         return;
      };
      let old = exit_of(&plan.data());
      let mut new = old.clone();

      if let Some(call) = call {
         new.call = call.to_string();
      }

      if let Some(next) = next {
         new.next = stripped(next).to_string();
      }

      if !new.is_replaced() {
         new.next.clear();
      }

      if new != old {
         self.edit("Exit", |plan| fades::set_exit(plan, &new.call, &new.next));
      }
   }

   fn set_steps(&mut self, text: &str) {
      let Some(plan) = &self.plan else {
         return;
      };
      let steps = steps_in(text);
      let is_same = plans::steps_of(&plan.data()).is_ok_and(|old| old == steps);

      if !is_same {
         self.edit("Frame steps", |plan| plans::set_steps(plan, &steps));
      }
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   /// The state of the chosen transition at the bar's call.
   fn moment(&self) -> Outcome<Option<FadeMoment>> {
      match (&self.plan, self.fade) {
         (Some(plan), Some(moment)) => fade_at(&plan.data(), moment, self.bar.frame()),
         _ => Ok(None),
      }
   }

   fn follow_fade(&mut self) {
      let calls = match (&self.plan, self.fade) {
         (Some(plan), Some(moment)) => {
            let data = plan.data();
            let frames = fade_style(&data).and_then(|style| {
               let fade = fade_of(&fades::transition(&data, moment))?;
               Ok(fade_frames(fade.as_ref(), &style).len())
            });
            frames.unwrap_or(0)
         }
         _ => 0,
      };
      self.calls = calls;
      self.bar.set_range(0, calls as i64 - 1);
   }

   /// Draws the screen at the transition's call.
   fn draw(&mut self) -> Outcome<()> {
      let (Some(plan), Some(manifest)) = (self.plan.clone(), self.manifest()) else {
         self.call_text.clear();
         self.desk.show("preview", None, PREVIEW_ZOOM);
         return Ok(());
      };
      let shown = self.moment().and_then(|fade| {
         self.call_text = match (self.fade, &fade) {
            (None, _) => String::new(),
            (Some(moment), None) => format!("{moment}: no fade"),
            (Some(moment), Some(fade)) => format!(
               "{moment}: call {} of {}, BG {} / OBJ {} of {FULL}",
               self.bar.frame() + 1,
               self.calls.max(1),
               fade.amounts.background,
               fade.amounts.objects
            ),
         };
         let options = ViewOptions {
            with_later: self.with_later,
            fade,
            has_guides: self.has_guides,
         };
         render(&plan.data(), &manifest, &options)
      });
      let (image, problem) = match shown {
         Ok(image) => (Some(image), None),
         Err(problem) => (None, Some(problem)),
      };
      self.desk.show("preview", image, PREVIEW_ZOOM);
      problem.map_or(Ok(()), Err)
   }

   fn follow_report(&mut self) {
      let drawn = self.draw();
      let mut report = Report::default();

      if let Some(plan) = &self.plan {
         let data = plan.data();
         report.exit = match exit_frames(&data) {
            Ok(frames) => frames
               .iter()
               .map(|(frame, what)| format!("frame {frame}: {what}"))
               .collect::<Vec<_>>()
               .join("\n"),
            Err(problem) => problem.message().to_string(),
         };

         if let Some(manifest) = self.manifest() {
            let checked = drawn.and_then(|()| {
               let problems = check(&data, Some(&manifest), self.with_later)?;
               report.memory = memory_lines(&data, &manifest, self.with_later)?.join("\n");
               Ok(problems)
            });
            let problems = checked.unwrap_or_else(|problem| {
               vec![Problem {
                  severity: Severity::Error,
                  place: "plan".into(),
                  message: problem.message().to_string(),
               }]
            });
            report.problems = problems.iter().map(Problem::to_string).collect();

            if problems.is_empty() {
               report.problems.push("ok: plan: no problems".into());
            }
         }
      }

      self.report = report;
   }

   // -- the form -----------------------------------------------------------------------------------------------------
}

impl Panel for ScreenPlansPanel {
   fn id(&self) -> &'static str {
      "screen_plans"
   }

   fn title(&self) -> &'static str {
      "Screen plans"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      let manifest = &self.desk.session.document;
      Some(Rc::clone(self.plan.as_ref().unwrap_or(manifest)))
   }

   fn shown(&mut self) {
      self.other = None;
      self.refresh();
   }

   fn refresh(&mut self) {
      self.files = plans::plan_files(&self.desk.session.document);

      if let Some(first) = self.files.first().filter(|_| self.plan.is_none()) {
         let session = &self.desk.session;
         self.plan = session.open_other(first, PLAN_SCHEMA, plans::open).ok();
      }

      let count = self
         .plan
         .as_ref()
         .map_or(0, |plan| items(&plan.data(), self.section).count());
      self.index = self.index.filter(|&index| index < count);
      self.follow_manifest();
      self.follow_fade();
      self.follow_report();
   }

   fn form(&self) -> Element {
      let panes = vec![
         self.plan_pane().wide(PLAN_WIDTH),
         self.item_pane().growing(),
         self.preview_pane().wide(PREVIEW_WIDTH),
      ];
      Element::group(
         Kind::Column,
         "plans_page",
         vec![
            self.top_bar(),
            Element::group(Kind::Split, "plan_panes", panes).growing(),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default().to_string();

      if self.bar.input(CALLS, id, &input) {
         return;
      }

      if let Some(key) = id.strip_prefix("field.") {
         self.set_field(key, &input);
         return;
      }

      match id {
         "plan" => {
            let is_open = self
               .plan
               .as_ref()
               .is_some_and(|plan| resolved(plan.path()) == Path::new(&text));

            if !is_open {
               self.open(Path::new(&text));
            }
         }
         "new" => {
            let name = Element::line("name", "Name (snake_case):", "menu");
            self.desk.ask(Ask::form(NEW, "New screen plan", "OK", vec![name]));
         }
         "open" => {
            let ask = Ask::path(OPEN, AskKind::OpenFile, "Open screen plan", &PLAN_PATTERNS);
            self.desk.ask(ask);
         }
         "export" => {
            let start = self.plan.as_ref().map(|plan| {
               let data = plan.data();
               let name = data.text("name").unwrap_or("screen");
               let folder = plan.path().parent().unwrap_or(Path::new(""));
               folder.join(format!("{name}_screen.h"))
            });
            let start = start.unwrap_or_default().to_string_lossy().into_owned();
            let ask =
               Ask::path(EXPORT, AskKind::SaveFile, "Export screen plan", &HEADER_PATTERNS).starting(start);
            self.desk.ask(ask);
         }
         "name" => {
            let name = stripped(&text);
            let plan = self.plan.as_ref();
            let is_same = plan.is_none_or(|plan| plan.data().text("name") == Some(name));

            if !is_same {
               self.edit("Plan name", |plan| plans::set_name(plan, name));
            }
         }
         "mode" => {
            if let Some(mode) = input.number() {
               self.edit("Display mode", |plan| plans::set_mode(plan, mode));
            }
         }
         "tree" => {
            let (section, index) = text.split_once(':').unwrap_or((&text, ""));

            if let Some(section) = Section::of_key(section) {
               (self.section, self.index) = (section, index.parse().ok());
            }
         }
         "add" => self.add(),
         "remove" | "up" | "down" => self.change_item(id),
         "steps" => self.set_steps(&text),
         "transitions" => {
            if let Input::EditCell(moment, _, text) = &input {
               self.set_transition(moment, text);
            }
         }
         "exit_call" => self.set_exit(Some(&text), None),
         "exit_next" => self.set_exit(None, Some(&text)),
         "later" => self.with_later = input.flag(),
         "guides" => self.has_guides = input.flag(),
         "fade" => {
            self.bar.stop();
            self.fade = TRANSITIONS.into_iter().find(|moment| *moment == text);
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      match id {
         NEW => {
            if let Some(name) = answer.name("name") {
               self.create(name);
            }
         }
         OPEN => {
            if let Some(path) = answer.value("path") {
               self.open(Path::new(path));
            }
         }
         EXPORT => {
            if let Some(path) = answer.value("path") {
               self.export(Path::new(path));
            }
         }
         _ => {}
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      if self.calls == 0 {
         return Vec::new();
      }

      let mut elements = self.bar.moving(CALLS);
      elements.push(Element::text("call_text", &self.call_text));
      elements
   }

   fn is_moving(&self) -> bool {
      self.bar.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.bar.tick(now) {
         // What is wrong with the plan was told when it changed.
         let _ = self.draw();
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
   }
}
