//! The Battle page: the navigator with its panels, the Battle menu, and what shows without battle data.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::{Desk, Manifest, Panel, column, row};
use super::new_form::{NewDeed, NewForm};
use super::session::{BattleSession, EFFECTS_PANEL};
use crate::battle::{BattleProject, split, split_needed};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::studio::GameRef;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind, MenuItem, Row};
use crate::studio::native::Part;
use crate::studio::page::{Answer, Ask, AskKind, Completion, Page};

mod files;

/// The project manifest's key of the battle data.
const BATTLE_KEY: &str = "battle";

/// Ends a panel's name in front of the names of its elements; no panel's name holds it.
const PANEL_MARK: char = '\u{1D}';

/// Starts the key of a group in the navigator.
const GROUP_ROW: &str = "group:";

const NAVIGATOR: &str = "battle.nav";
const NEW: &str = "battle.new";
const OPEN: &str = "battle.open";
const SAVE_FILE: &str = "battle.save_file";
const MIGRATE: &str = "battle.migrate";
const VALIDATE: &str = "battle.validate";
const SETTLE: &str = "battle.settle";
const SPLIT: &str = "battle.split";
const FOLDER: &str = "battle.folder";

/// Width the navigator starts with, in pixels.
const NAVIGATOR_WIDTH: i32 = 290;

/// The most characters of a problem the line under the navigator shows.
const PROBLEM_LETTERS: usize = 120;

/// Milliseconds without a change before the battle data is compiled again.
const QUIET_TIME: u64 = 250;

/// The names battle data has.
const PATTERNS: [&str; 2] = ["battle.json", "*.json"];

const MIGRATE_TITLE: &str = "Migrate stages and chart";
const MIGRATE_QUESTION: &str = "This battle data has stage or type chart data of an older version (rules tables, \
                                stage_names, a stat's stage flag, a multiplier chart), which the engine no longer \
                                reads. Migrate it now? The values move into the stages list and the chart's tiers \
                                (one undo step).";
const OPEN_TITLE: &str = "Open battle data";

const NO_BATTLE_HEADING: &str = "No battle data is open";
const NO_BATTLE_TEXT: &str = "Open a game's battle data (its battle.json) or create new battle data to start editing \
                              its content (species, moves, types, parties, presenters), its structure and its logic.";

/// A group of panels in the navigator.
pub struct Group {
   id: &'static str,
   title: &'static str,
   /// The document its panels edit, unless a panel says otherwise.
   manifest: Manifest,
   panels: Vec<Box<dyn Panel>>,
}

impl Group {
   /// A group; without panels it does not show.
   pub fn new(
      id: &'static str,
      title: &'static str,
      manifest: Manifest,
      panels: Vec<Box<dyn Panel>>,
   ) -> Self {
      Self {
         id,
         title,
         manifest,
         panels,
      }
   }
}

/// Makes the groups for battle data.
type MakeGroups = fn(&Rc<BattleSession>) -> Vec<Group>;

/// What waits until unsaved changes are settled.
#[derive(Clone, Debug)]
enum Next {
   New,
   Open(PathBuf),
}

/// The open battle data with its panels.
struct OpenBattle {
   session: Rc<BattleSession>,
   groups: Vec<Group>,
   /// The groups that are closed in the navigator.
   closed: Vec<&'static str>,
   /// The group and the place in it of the panel in front.
   front: (usize, usize),
   /// The state of the documents seen last, and when it was new.
   seen: Option<(u64, u64)>,
}

/// The Battle page.
pub struct BattlePage {
   game: GameRef,
   make_groups: MakeGroups,
   open: Option<OpenBattle>,
   /// Why the battle data the game names cannot be shown.
   problem: Option<String>,
   form: Option<NewForm>,
   next: Option<Next>,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
}

/// A document's file name, marked while it has changes.
fn file_text(document: &DocumentRef) -> String {
   let name = document.path().file_name().unwrap_or_default().to_string_lossy();
   let mark = if document.is_dirty() { " *" } else { "" };
   format!("{name}{mark}")
}

impl OpenBattle {
   fn panel(&self) -> Option<&dyn Panel> {
      let (group, at) = self.front;
      let panel = self.groups.get(group)?.panels.get(at)?;
      Some(panel.as_ref())
   }

   fn panel_mut(&mut self) -> Option<&mut (dyn Panel + 'static)> {
      let (group, at) = self.front;
      let panel = self.groups.get_mut(group)?.panels.get_mut(at)?;
      Some(panel.as_mut())
   }

   fn prefix(&self) -> String {
      let id = self.panel().map(Panel::id).unwrap_or_default();
      format!("{id}{PANEL_MARK}")
   }

   /// The place of the panel with a name.
   fn place_of(&self, id: &str) -> Option<(usize, usize)> {
      let mut groups = self.groups.iter().enumerate();
      groups.find_map(|(group, own)| {
         let at = own.panels.iter().position(|panel| panel.id() == id)?;
         Some((group, at))
      })
   }

   fn show(&mut self, id: &str) -> bool {
      let Some(place) = self.place_of(id) else {
         return false;
      };

      if place != self.front {
         self.panel_mut().into_iter().for_each(|panel| panel.hidden());
         self.front = place;
      }

      let group = self.groups[place.0].id;
      self.closed.retain(|closed| *closed != group);
      self.refresh();
      true
   }

   fn refresh(&mut self) {
      if let Some(panel) = self.panel_mut() {
         panel.desk_mut().touch();
         panel.refresh();
      }
   }

   fn document_of(&self, manifest: Manifest) -> &DocumentRef {
      let project = &self.session.project;

      match manifest {
         Manifest::Content => project.battle(),
         Manifest::Structure => project.structure(),
         Manifest::Ruleset => project.ruleset(),
      }
   }

   fn navigator(&self) -> Element {
      let mut rows = Vec::new();

      for group in self.groups.iter().filter(|group| !group.panels.is_empty()) {
         let own = self.document_of(group.manifest);
         let key = format!("{GROUP_ROW}{}", group.id);
         let cells = [group.title.to_string(), file_text(own)];
         rows.push(
            Row::new(key, cells)
               .grouping(!self.closed.contains(&group.id))
               .bold(),
         );
         rows.extend(group.panels.iter().map(|panel| {
            let other = panel.document().filter(|document| !Rc::ptr_eq(document, own));
            let file = other.as_ref().map(file_text).unwrap_or_default();
            let edited = panel
               .document()
               .map(|document| format!("Edits {}", file_text(&document)));
            Row::new(panel.id(), [panel.title(), file])
               .below(1)
               .with_tip(edited.unwrap_or_default())
         }));
      }

      let chosen = self.panel().map(Panel::id).unwrap_or_default();
      let mut shown = vec![Element::rows(NAVIGATOR, chosen, rows).growing()];
      shown.extend(self.remarks());
      column("battle.side", shown).wide(NAVIGATOR_WIDTH)
   }

   /// The file the panel in front edits, and whether the battle data compiles.
   fn remarks(&self) -> Vec<Element> {
      let document = self.panel().and_then(|panel| panel.document());
      let editing = document.map(|document| format!("Editing {}", file_text(&document)));
      let (verdict, tip) = match self.session.verdict() {
         None => (String::new(), String::new()),
         Some(Ok(())) => ("battle data compiles".to_string(), String::new()),
         Some(Err(problem)) => {
            let text = format!("compile error: {problem}");
            (shortened(&text), text)
         }
      };
      vec![
         Element::note("battle.file", editing.unwrap_or_default()),
         Element::note("battle.compiled", verdict).with_tip(tip),
      ]
   }

   fn form(&self) -> Element {
      let prefix = self.prefix();
      let panel = self.panel().map(|panel| panel.form().prefixed(&prefix));
      let front = Element::group(Kind::Column, "battle.panel", panel.into_iter().collect());
      Element::group(
         Kind::Split,
         "battle.split",
         vec![self.navigator(), front.growing()],
      )
      .growing()
   }

   /// The panel in front without the navigator; what the navigator tells stands below it.
   fn front_form(&self) -> Element {
      let prefix = self.prefix();
      let mut shown: Vec<Element> = self
         .panel()
         .map(|panel| panel.form().prefixed(&prefix))
         .into_iter()
         .collect();
      shown.extend(self.remarks());
      Element::group(Kind::Column, "battle.panel", shown).growing()
   }

   /// Compiles a while after the last change, beside the window. Tells whether there is a new result.
   fn follow(&mut self, now: u64) -> bool {
      if self.session.take_checked() {
         self.seen = None;
         return true;
      }

      if !self.session.is_stale() {
         self.seen = None;
         return false;
      }

      let state = self.session.revision();
      let since = match self.seen {
         Some((seen, since)) if seen == state => since,
         _ => {
            self.seen = Some((state, now));
            now
         }
      };

      if now.saturating_sub(since) >= QUIET_TIME {
         self.session.check();
      }

      false
   }
}

fn shortened(text: &str) -> String {
   match text.char_indices().nth(PROBLEM_LETTERS) {
      Some((end, _)) => format!("{}...", &text[..end]),
      None => text.to_string(),
   }
}

impl BattlePage {
   /// The page for a game: with the battle data its project names.
   pub fn new(game: &GameRef, make_groups: MakeGroups) -> Self {
      let mut page = Self {
         game: Rc::clone(game),
         make_groups,
         open: None,
         problem: None,
         form: None,
         next: None,
         changes: 0,
         status: None,
         ask: None,
      };

      page.open_named();
      page
   }

   /// Opens the battle data the game names, if it names some.
   fn open_named(&mut self) {
      if let Some(path) = self.game.named_file(BATTLE_KEY) {
         self.open_file(&path);
      }
   }

   /// Brings a panel to the front. Tells whether there is one.
   pub fn show_panel(&mut self, id: &str) -> bool {
      self.changes += 1;
      self.open.as_mut().is_some_and(|open| open.show(id))
   }

   fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask = Some(Ask::tell(title, problem));
   }

   // -- battle data --------------------------------------------------------------------------------------------------

   // -- the menu -----------------------------------------------------------------------------------------------------

   fn refresh(&mut self) {
      self.open.iter_mut().for_each(OpenBattle::refresh);
   }

   /// Runs an entry of the Battle menu, or a button of the page without battle data. Tells whether it is one.
   fn own_command(&mut self, id: &str) -> bool {
      match id {
         NEW => self.settle(Next::New),
         OPEN => self.ask = Some(Ask::path(OPEN, AskKind::OpenFile, OPEN_TITLE, &PATTERNS)),
         SAVE_FILE => self.save_file(),
         MIGRATE => self.migrate(),
         VALIDATE => self.validate(),
         _ => return false,
      }

      self.changes += 1;
      true
   }

   /// Takes the answer to a question of the page itself. Tells whether it was one.
   fn own_answer(&mut self, id: &str, answer: &Answer) -> bool {
      let path = answer.value("path").filter(|path| !path.is_empty());

      match id {
         OPEN => path
            .iter()
            .for_each(|path| self.settle(Next::Open(PathBuf::from(path)))),
         FOLDER => {
            if let (Some(form), Some(path)) = (&mut self.form, path) {
               form.folder = path.to_string();
            }
         }
         SETTLE => self.answer_settle(answer),
         SPLIT => self.answer_split(answer),
         MIGRATE => match answer {
            Answer::Accept(_) => self.migrate(),
            _ => self.say(format!(
               "Old stage / chart data: Battle > {MIGRATE_TITLE} migrates it"
            )),
         },
         _ => return false,
      }

      self.changes += 1;
      true
   }

   fn form_input(&mut self, id: &str, input: &Input) {
      let Some(form) = &mut self.form else {
         return;
      };

      match form.input(id, input) {
         NewDeed::Changed => {}
         NewDeed::Browse => {
            let title = "Folder for the new battle data";
            self.ask = Some(Ask::path(FOLDER, AskKind::Folder, title, &[]));
         }
         NewDeed::Cancel => self.form = None,
         NewDeed::Open(path) => self.open_file(&path),
      }
   }

   fn navigate(&mut self, input: &Input) {
      let Some(open) = &mut self.open else {
         return;
      };

      match input {
         Input::Value(key) => {
            open.show(key);
         }
         Input::OpenRow(key, is_open) => {
            let id = key.strip_prefix(GROUP_ROW);
            let group = open.groups.iter().find(|group| Some(group.id) == id);

            if let Some(id) = group.map(|group| group.id) {
               open.closed.retain(|closed| *closed != id);

               if !is_open {
                  open.closed.push(id);
               }
            }
         }
         _ => {}
      }
   }

   /// Goes to the panel another one asked for.
   fn follow_jump(&mut self) {
      let Some(open) = &mut self.open else {
         return;
      };
      let Some(jump) = open.session.take_jump() else {
         return;
      };

      // What the panel said goes on being shown.
      if let Some(said) = desk_of(open).and_then(Desk::take_status) {
         self.status = Some(said);
      }

      if !open.show(&jump.panel) {
         let problem = if jump.panel == EFFECTS_PANEL {
            "no Effects page here (open the battle editor's Logic group)".to_string()
         } else {
            format!("no {} page here", jump.panel)
         };
         self.say(format!("{}: {problem}", jump.chosen));
         return;
      }

      let panel = open.panel_mut();
      let is_there = jump.chosen.is_empty() || panel.is_some_and(|panel| panel.choose(&jump.chosen));
      open.refresh();

      if !is_there {
         let list = if jump.panel == EFFECTS_PANEL {
            "the Effects page's owners"
         } else {
            "what the page shows"
         };
         self.say(format!("{}: not among {list}", jump.chosen));
      }
   }

   /// The panel in front, with an element's name in it, when the name is one of its own.
   fn own_panel<'a>(&mut self, id: &'a str) -> Option<(&mut (dyn Panel + 'static), &'a str)> {
      let open = self.open.as_mut()?;
      let (panel, inner) = id.split_once(PANEL_MARK)?;
      let is_front = open.panel().is_some_and(|front| front.id() == panel);
      Some((open.panel_mut().filter(|_| is_front)?, inner))
   }

   fn start_page(&self) -> Element {
      column(
         "battle.none",
         vec![
            Element::heading("battle.none_heading", NO_BATTLE_HEADING),
            Element::text("battle.none_text", NO_BATTLE_TEXT),
            Element::problem("battle.problem", self.problem.as_deref().unwrap_or_default()),
            row(
               "battle.none_buttons",
               vec![
                  Element::button(OPEN, "Open battle data...", ""),
                  Element::button(NEW, "New battle data...", ""),
               ],
            ),
         ],
      )
   }
}

/// The desk of the panel in front.
fn desk_of(open: &mut OpenBattle) -> Option<&mut Desk> {
   open.panel_mut().map(Panel::desk_mut)
}

impl Page for BattlePage {
   fn id(&self) -> &str {
      "battle"
   }

   fn title(&self) -> &str {
      "Battle"
   }

   fn revision(&self) -> u64 {
      let Some(open) = &self.open else {
         return self.changes;
      };
      let panels = open.groups.iter().flat_map(|group| &group.panels);
      let own: u64 = panels.map(|panel| panel.desk().changes()).sum();
      self.changes + own + open.session.revision()
   }

   fn form(&self) -> Element {
      match (&self.form, &self.open) {
         (Some(form), _) => form.form(),
         (None, Some(open)) => open.form(),
         (None, None) => self.start_page(),
      }
   }

   fn parts(&self) -> Vec<Part> {
      let open = self.open.as_ref().filter(|_| self.form.is_none());
      let groups = open.into_iter().flat_map(|open| &open.groups);
      let part = |group: &Group, panel: &dyn Panel| Part {
         id: panel.id().to_string(),
         title: panel.title().to_string(),
         group: group.title.to_string(),
         tip: panel
            .document()
            .map(|document| format!("Edits {}", file_text(&document)))
            .unwrap_or_default(),
      };
      groups
         .flat_map(|group| group.panels.iter().map(move |panel| part(group, panel.as_ref())))
         .collect()
   }

   fn front_part(&self) -> Option<String> {
      let open = self.open.as_ref().filter(|_| self.form.is_none())?;
      Some(open.panel()?.id().to_string())
   }

   fn front_form(&self) -> Element {
      match self.open.as_ref().filter(|_| self.form.is_none()) {
         Some(open) => open.front_form(),
         None => self.form(),
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      let Some(open) = self.open.as_ref().filter(|_| self.form.is_none()) else {
         return Vec::new();
      };
      let prefix = open.prefix();
      let elements = open.panel().map(Panel::hover_elements).unwrap_or_default();
      elements
         .into_iter()
         .map(|element| element.prefixed(&prefix))
         .collect()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.form.is_some() {
         self.changes += 1;
         self.form_input(id, &input);
         return;
      }

      if id == NAVIGATOR {
         self.changes += 1;
         self.navigate(&input);
         return;
      }

      if self.own_command(id) {
         return;
      }

      if let Some((panel, inner)) = self.own_panel(id) {
         let prefix = format!("{}{PANEL_MARK}", panel.id());

         // The tabs inside a panel name their pages with the prefix they were given.
         let own = match input {
            Input::Value(value) => {
               Input::Value(value.strip_prefix(&prefix).map(str::to_string).unwrap_or(value))
            }
            other => other,
         };
         panel.desk_mut().touch();
         panel.input(inner, own);
         panel.refresh();
      }

      self.follow_jump();
   }

   fn row_menu(&self, id: &str, row: Option<&str>) -> Vec<MenuItem> {
      let panel = self.open.as_ref().and_then(OpenBattle::panel);
      let inner = id.split_once(PANEL_MARK).map(|(_, inner)| inner);
      panel
         .zip(inner)
         .map(|(panel, inner)| panel.row_menu(inner, row))
         .unwrap_or_default()
   }

   fn menu_chosen(&mut self, id: &str, row: Option<&str>, item: &str) {
      if let Some((panel, inner)) = self.own_panel(id) {
         panel.desk_mut().touch();
         panel.menu_chosen(inner, row, item);
         panel.refresh();
      }

      self.follow_jump();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      let (panel, inner) = self.own_panel(id)?;
      panel.canvas(inner)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      if let Some(ask) = self.ask.take() {
         return Some(ask);
      }

      let open = self.open.as_mut()?;
      let prefix = open.prefix();
      let mut ask = desk_of(open)?.take_ask()?;
      ask.id.insert_str(0, &prefix);
      Some(ask)
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if self.own_answer(id, answer) {
         return;
      }

      if let Some((panel, inner)) = self.own_panel(id) {
         panel.desk_mut().touch();

         // A closed question changes nothing; what a panel keeps for it is replaced by the next one.
         if *answer != Answer::Cancel {
            panel.answer(inner, answer);
         }

         panel.refresh();
      }

      self.follow_jump();
   }

   fn take_status(&mut self) -> Option<String> {
      let of_panel = self.open.as_mut().and_then(|open| desk_of(open)?.take_status());
      self.status.take().or(of_panel)
   }

   fn shown(&mut self) {
      if self.open.is_none() && self.problem.is_none() && self.form.is_none() {
         self.open_named();
      }

      self.refresh();
   }

   fn hidden(&mut self) {
      let panel = self.open.as_mut().and_then(OpenBattle::panel_mut);
      panel.into_iter().for_each(|panel| panel.hidden());
   }

   fn menus(&self) -> Vec<MenuItem> {
      let is_open = self.open.is_some();
      let document = self.open.as_ref().and_then(|open| open.panel()?.document());
      let has_changes = document.is_some_and(|document| document.is_dirty());
      let entry = |id: &str, label: &str, enabled: bool| MenuItem::command(id, label, "", enabled);
      vec![MenuItem::submenu(
         "Battle",
         vec![
            entry(NEW, "New battle data...", true),
            entry(OPEN, "Open battle data...", true),
            entry(SAVE_FILE, "Save this file", has_changes),
            MenuItem::line(),
            entry(VALIDATE, "Validate", is_open),
            entry(MIGRATE, MIGRATE_TITLE, is_open),
         ],
      )]
   }

   fn command(&mut self, id: &str) {
      self.own_command(id);
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      let panel = self.open.as_ref().and_then(OpenBattle::panel);
      let inner = id.split_once(PANEL_MARK).map(|(_, inner)| inner);
      panel
         .zip(inner)
         .map(|(panel, inner)| panel.complete(inner, text, cursor))
         .unwrap_or_default()
   }

   fn cursor_moved(&mut self, id: &str, cursor: usize) {
      if let Some((panel, inner)) = self.own_panel(id) {
         panel.cursor_moved(inner, cursor);
      }
   }

   fn is_moving(&self) -> bool {
      // A panel can be at work, such as running the bench, while another one is in front.
      self.open.as_ref().is_some_and(|open| {
         let mut panels = open.groups.iter().flat_map(|group| &group.panels);
         open.session.is_stale() || panels.any(|panel| panel.is_moving())
      })
   }

   fn tick(&mut self, now: u64) {
      let Some(open) = &mut self.open else {
         return;
      };

      if open.follow(now) {
         open.refresh();
      }

      let panels = open.groups.iter_mut().flat_map(|group| &mut group.panels);
      panels
         .filter(|panel| panel.is_moving())
         .for_each(|panel| panel.tick(now));
   }

   fn show_part(&mut self, id: &str) -> bool {
      self.show_panel(id)
   }

   fn file(&self) -> Option<PathBuf> {
      Some(self.open.as_ref()?.session.project.battle().path().to_path_buf())
   }

   fn is_dirty(&self) -> bool {
      self
         .open
         .as_ref()
         .is_some_and(|open| open.session.project.is_dirty())
   }

   fn undo_label(&self) -> Option<String> {
      self.open.as_ref()?.panel()?.document()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.open.as_ref()?.panel()?.document()?.redo_label()
   }

   fn undo(&mut self) {
      let document = self.open.as_ref().and_then(|open| open.panel()?.document());
      document.iter().for_each(|document| {
         document.undo();
      });
      self.refresh();
   }

   fn redo(&mut self) {
      let document = self.open.as_ref().and_then(|open| open.panel()?.document());
      document.iter().for_each(|document| {
         document.redo();
      });
      self.refresh();
   }

   fn save(&mut self) -> Outcome<()> {
      let Some(open) = &self.open else {
         return Ok(());
      };
      let saved = open.session.project.save_all();

      // The page follows the saved files now, not at the next input, which it would take for out of date.
      self.refresh();
      saved
   }
}
