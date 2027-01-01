//! The panel of the effect logic: every owner with its handlers, edited as blocks or as text.

use std::rc::Rc;

use super::blocks::{BlockDeed, BlockScene, BlockView, TreeChange};
use super::effect_text::{EffectWords, completion_words, reported_marks};
use super::expression_code::complete_word;
use super::owner_tree::{OWNERS, OwnerTree};
use super::pickers::{HookPicker, titled};
use crate::battle::effect_catalog::{hook_catalog, language_words};
use crate::battle::effect_checks::{HandlerBudget, diagnostic_line};
use crate::battle::effect_edits::set_per_foe;
use crate::battle::effect_handlers::{MEMBER_KEYS, handler_line, member_of};
use crate::battle::effect_owners::{owner_list, owner_reference, split_owner};
use crate::compilers::effects::hooks::PER_FOE_WORD;
use crate::compilers::effects::{Diagnostic, Severity, SourceError};
use crate::documents::DocumentRef;
use crate::json::Json;
use crate::studio::battle::parts::{BudgetRow, budget_bars_saying};
use crate::studio::battle::{BattleSession, Desk, EFFECTS_PANEL, Panel, column, row};
use crate::studio::form::{Element, Input, Kind, Mark, Reveal, Row, Tone};
use crate::studio::page::{Answer, Completion};

mod form;

const ADD_LOGIC: &str = "logic.add";
const REMOVE_LOGIC: &str = "logic.remove";
const GIVE_LOGIC: &str = "logic.give";
const HANDLERS: &str = "handlers";
const ADD_HANDLER: &str = "handler.add";
const SET_HOOK: &str = "handler.set";
const REMOVE_HANDLER: &str = "handler.remove";
const HANDLER_UP: &str = "handler.up";
const HANDLER_DOWN: &str = "handler.down";
const PER_FOE: &str = "handler.per_foe";
const VIEW: &str = "view";
const BLOCKS_TAB: &str = "blocks_tab";
const TEXT_TAB: &str = "text_tab";
const SOURCE: &str = "source";
const DIAGNOSTICS: &str = "diagnostics";
const GO_TO: &str = "go_to";

/// The label of a change of the text.
const TEXT_LABEL: &str = "Edit logic text";

/// The code of a source that cannot be read.
const SYNTAX: &str = "syntax";

/// Between an owner and a place in its source when another panel asks to see one.
const PLACE_MARK: char = '@';

/// Widths the owners and the handlers start with, in pixels.
const OWNERS_WIDTH: i32 = 230;
const HANDLERS_WIDTH: i32 = 260;

/// A place in the source of an owner ("move:tackle"), for [`BattleSession::jump_to`].
pub fn source_place(owner: &str, file: &str, line: i64, column: i64) -> String {
   format!("{owner}{PLACE_MARK}{file}:{line}:{column}")
}

/// The owner, the source, the line and the column of a place.
fn read_place(text: &str) -> Option<(&str, &str, usize, usize)> {
   let (owner, place) = text.rsplit_once(PLACE_MARK)?;
   let (place, column) = place.rsplit_once(':')?;
   let (file, line) = place.rsplit_once(':')?;
   Some((owner, file, line.parse().ok()?, column.parse().ok()?))
}

/// An owner: its kind and name.
type Owner = (String, String);

/// The text view.
#[derive(Default)]
struct TextView {
   /// The source it shows.
   file: Option<String>,
   text: String,
   marks: Vec<Mark>,
   reveal: Reveal,
   /// Every word of the language and of the battle.
   words: Vec<String>,
}

/// The hook, phase or point a handler answers.
#[derive(Clone, PartialEq, Eq)]
struct Answered {
   owner: Option<(String, String)>,
   handler: Option<usize>,
   member: Option<(&'static str, String)>,
   per_foe: bool,
}

/// The panel.
pub struct EffectsPanel {
   desk: Desk,
   owners: OwnerTree,
   owner: Option<Owner>,
   /// The chosen handler's place among the owner's; comments count.
   handler: Option<usize>,
   /// The owner's last tree that could be read.
   tree: Option<Json>,
   /// Whether the blocks can be changed: the owner's source can be read.
   is_usable: bool,
   /// Whether a source cannot be read.
   is_broken: bool,
   /// The first source that cannot be read.
   problem: Option<SourceError>,
   diagnostics: Vec<Diagnostic>,
   /// The chosen handler's costs; nothing while the logic has errors.
   budget: Option<HandlerBudget>,
   has_budgets: bool,
   picker: HookPicker,
   per_foe: bool,
   /// What the picker followed last: another choice made in it stays until this changes.
   followed: Option<Answered>,
   blocks: BlockView,
   view: &'static str,
   text: TextView,
   words: EffectWords,
   /// The battle's state and the owner that is shown.
   seen: Option<(Vec<u64>, Option<Owner>)>,
}

impl TextView {
   fn show(&mut self, line: usize, column: usize) {
      self.reveal = Reveal {
         line,
         column,
         request: self.reveal.request + 1,
      };
   }
}

fn is_comment(handler: &Json) -> bool {
   handler.text("stmt") == Some("comment")
}

impl EffectsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         owners: OwnerTree::default(),
         owner: None,
         handler: None,
         tree: None,
         is_usable: false,
         is_broken: false,
         problem: None,
         diagnostics: Vec::new(),
         budget: None,
         has_budgets: false,
         picker: HookPicker::default(),
         per_foe: false,
         followed: None,
         blocks: BlockView::default(),
         view: BLOCKS_TAB,
         text: TextView::default(),
         words: EffectWords::default(),
         seen: None,
      }
   }

   fn reference(&self) -> Option<String> {
      self
         .owner
         .as_ref()
         .map(|(kind, name)| owner_reference(kind, name))
   }

   fn has_logic(&self) -> bool {
      self
         .owner
         .as_ref()
         .is_some_and(|(kind, name)| self.owners.owner(kind, name).is_some())
   }

   fn handlers(&self) -> &[Json] {
      self.tree.as_ref().map_or(&[], |tree| tree.entries(HANDLERS))
   }

   fn handler_node(&self) -> Option<&Json> {
      self.handlers().get(self.handler?)
   }

   // -- following ----------------------------------------------------------------------------------------------------

   /// Reads everything again that follows from the documents and the owner.
   fn read(&mut self) {
      let project = Rc::clone(&self.desk.project);
      self.is_broken = !self.owners.follow(&project);
      let effects = project.effects();

      if !self
         .text
         .file
         .as_ref()
         .is_some_and(|file| effects.contains_key(file))
      {
         self.text.file = effects.keys().next().cloned();
      }

      let row = self
         .owner
         .as_ref()
         .and_then(|(kind, name)| self.owners.owner(kind, name));
      let has_logic = row.is_some();

      if let Some(row) = row {
         self.text.file = Some(row.file.clone());
      }

      let problem_of = |file: &String| project.source_problem(file).ok().flatten();
      let own_problem = self.text.file.as_ref().and_then(problem_of);

      if has_logic && own_problem.is_none() {
         let reference = self.reference().unwrap_or_default();
         self.tree = project.owner_tree(&reference).ok();
      } else if !has_logic && !self.is_broken {
         self.tree = None;
      }

      self.is_usable = has_logic && own_problem.is_none() && self.tree.is_some();
      self.problem = own_problem.or_else(|| effects.keys().find_map(problem_of));
      self.diagnostics = project.logic_diagnostics().unwrap_or_default();

      let words = completion_words(&project);
      let language = language_words();
      let more = [
         language.keywords,
         language.primitives,
         language.owners,
         language.hooks,
         language.modes,
      ];
      self.text.words = words
         .iter()
         .cloned()
         .chain(more.into_iter().flatten().map(str::to_string))
         .collect();
      self.text.words.sort();
      self.text.words.dedup();
      self
         .blocks
         .set_names(project.logic_name_lists(), project.statement_templates(), words);

      let source = self
         .text
         .file
         .as_ref()
         .and_then(|file| project.effect_source(file).ok());
      self.text.text = source.map_or(String::new(), |source| source.source_text());
      let own = self
         .diagnostics
         .iter()
         .filter(|found| Some(&found.file) == self.text.file.as_ref() && found.line > 0);
      self.text.marks = self.words.marks(&self.text.text);
      let reported = reported_marks(&self.text.text, own);
      self.text.marks.extend(reported);
      self
         .picker
         .fill(&project, self.owner.as_ref().map(|(kind, _)| kind.as_str()));
      self.keep_handler();

      if self.followed.as_ref() != Some(&self.answered()) {
         self.show_member();
      }
   }

   /// What the chosen handler answers, and for whom.
   fn answered(&self) -> Answered {
      let node = self.handler_node();
      let member = node
         .and_then(member_of)
         .map(|(key, name)| (key, name.to_string()));
      let per_foe = node.is_some_and(|own| own.get(PER_FOE_WORD).is_some_and(Json::is_true));
      Answered {
         owner: self.owner.clone(),
         handler: self.handler,
         member,
         per_foe,
      }
   }

   /// Keeps the chosen handler among those there are.
   fn keep_handler(&mut self) {
      let is_fine = self.handler_node().is_some_and(|own| !is_comment(own));

      if !is_fine {
         self.handler = self.handlers().iter().position(|own| !is_comment(own));
      }
   }

   /// Shows in the picker what the chosen handler answers.
   fn show_member(&mut self) {
      let answered = self.answered();
      self.per_foe = answered.per_foe;

      if let Some(member) = &answered.member {
         self.picker.choose(member);
      }

      self.followed = Some(answered);
   }

   fn read_budget(&mut self) {
      let budgets = self
         .reference()
         .filter(|_| self.is_usable)
         .and_then(|reference| self.desk.project.handler_budgets(&reference).ok().flatten());
      self.has_budgets = budgets.is_some();
      let own = budgets.and_then(|all| all.into_iter().find(|own| Some(own.index) == self.handler));
      self.budget = own;
   }

   fn follow_blocks(&mut self) {
      let reference = self.reference().unwrap_or_default();
      let project = Rc::clone(&self.desk.project);
      let scene = BlockScene {
         tree: self.tree.as_ref(),
         is_usable: self.is_usable,
         words: &self.words,
      };
      self.blocks.follow(&scene, |path| {
         project.expression_range(&reference, path, None).ok().flatten()
      });
   }

   // -- choosing -----------------------------------------------------------------------------------------------------

   fn pick_owner(&mut self, owner: Owner) {
      if self.owner.as_ref() == Some(&owner) {
         return;
      }

      let line = self.owners.owner(&owner.0, &owner.1).map(|row| row.line);
      self.owner = Some(owner);
      self.handler = None;
      self.tree = None;
      self.blocks.clear();

      if let Some(line) = line {
         self.text.show(usize::try_from(line).unwrap_or(1), 0);
      }
   }

   /// Chooses an owner by its reference, or its name alone. Tells whether it is there.
   fn choose_owner(&mut self, reference: &str) -> bool {
      let (kind, name) = split_owner(reference);
      let found = self.owners.owners.iter().find(|row| row.name == name);
      let kind = kind
         .map(str::to_string)
         .or_else(|| found.map(|row| row.kind.clone()));
      let Some(kind) = kind.filter(|kind| self.owners.reveal(kind, name)) else {
         return false;
      };
      self.pick_owner((kind, name.to_string()));
      true
   }

   fn pick_handler(&mut self, index: usize) {
      self.handler = Some(index);
      self.blocks.choose_handler(index);
      self.show_member();
   }

   /// Shows a place of a source; of another source, the owner around it is chosen.
   fn show_place(&mut self, file: &str, line: usize, column: usize) {
      if self.text.file.as_deref() != Some(file) {
         let at = i64::try_from(line.max(1)).unwrap_or(i64::MAX);
         let mut around = self.owners.owners.iter().rev();
         let around = around.find(|row| row.file == file && row.line <= at);

         if let Some(owner) = around.map(|row| (row.kind.clone(), row.name.clone())) {
            self.pick_owner(owner);
         } else {
            self.owner = None;
         }

         self.text.file = Some(file.to_string());
         self.seen = None;
      }

      self.view = TEXT_TAB;

      if line > 0 {
         self.text.show(line, column);
      }
   }

   fn show_diagnostic(&mut self, index: usize) {
      if let Some(found) = self.diagnostics.get(index).cloned() {
         let file = Some(found.file)
            .filter(|file| !file.is_empty())
            .or(self.text.file.clone());
         let line = usize::try_from(found.line).unwrap_or_default();
         let column = usize::try_from(found.column).unwrap_or_default();
         self.show_place(&file.unwrap_or_default(), line, column.max(1));
      }
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   /// Changes the owner's tree and writes it, as one step.
   fn change_tree(&mut self, label: &str, change: TreeChange) -> bool {
      let Some(reference) = self.reference().filter(|_| self.is_usable) else {
         return false;
      };
      let changed = self.desk.edit(label, |project| {
         let mut tree = project.owner_tree(&reference)?;
         let chosen = change(&mut tree)?;
         project.set_owner_tree(&reference, &tree, label)?;
         Ok(chosen)
      });

      if let Some(Some(path)) = &changed {
         self.blocks.choose_statement(path.clone());
      }

      changed.is_some()
   }

   /// Changes the list of the owner's handlers.
   fn change_handlers(&mut self, label: &str, change: impl FnOnce(&mut Vec<Json>) + 'static) -> bool {
      self.change_tree(
         label,
         Box::new(move |tree| {
            if !tree.has(HANDLERS) {
               tree.set(HANDLERS, Json::Array(Vec::new()));
            }

            if let Some(handlers) = tree.list_mut(HANDLERS) {
               change(handlers);
            }

            Ok(None)
         }),
      )
   }

   fn add_handler(&mut self) {
      let Some((key, name)) = self.picker.member() else {
         return;
      };
      let mut handler = Json::object([(key, name.into()), ("body", Json::Array(Vec::new()))]);

      if key == "on" && self.per_foe && self.picker.takes_per_foe() {
         set_per_foe(&mut handler, true);
      }

      let last = self.handlers().len();

      if self.change_handlers("Add handler", |handlers| handlers.push(handler)) {
         self.handler = Some(last);
         self.blocks.choose_handler(last);
      }
   }

   fn set_hook(&mut self) {
      if let (Some((key, name)), Some(at)) = (self.picker.member(), self.handler) {
         self.change_handlers("Set hook", move |handlers| {
            if let Some(handler) = handlers.get_mut(at) {
               for old in MEMBER_KEYS.iter().chain([&PER_FOE_WORD]) {
                  handler.remove(old);
               }

               handler.set(key, name);
            }
         });
      }
   }

   fn remove_handler(&mut self) {
      if let Some(at) = self.handler {
         self.handler = None;
         self.change_handlers("Remove handler", move |handlers| {
            if at < handlers.len() {
               handlers.remove(at);
            }
         });
      }
   }

   fn move_handler(&mut self, is_down: bool) {
      let count = self.handlers().len();
      let at = self.handler.unwrap_or_default();
      let other = if is_down {
         Some(at + 1).filter(|other| *other < count)
      } else {
         at.checked_sub(1)
      };
      let Some(other) = other.filter(|_| self.handler.is_some()) else {
         return;
      };

      if self.change_handlers("Move handler", move |handlers| handlers.swap(at, other)) {
         self.handler = Some(other);
         self.blocks.choose_handler(other);
      }
   }

   fn change_per_foe(&mut self, is_per_foe: bool) {
      self.per_foe = is_per_foe;

      if let Some(at) = self.handler {
         self.change_handlers("per_foe", move |handlers| {
            handlers
               .get_mut(at)
               .into_iter()
               .for_each(|own| set_per_foe(own, is_per_foe));
         });
      }
   }

   fn ask_who_gets_it(&mut self) {
      let Some((kind, name)) = self.owner.clone().filter(|_| self.is_usable) else {
         return;
      };
      let Some(list) = owner_list(&kind) else {
         // A rule of the game's own belongs to no entry: it takes any name.
         self
            .desk
            .ask_name(GIVE_LOGIC, "Rename global rule", "New name:", &name);
         return;
      };
      let entries = self.desk.project.list(list);
      let names = entries.iter().filter_map(|entry| entry.text("name"));
      let free: Vec<String> = names
         .filter(|name| self.owners.owner(&kind, name).is_none())
         .map(str::to_string)
         .collect();
      drop(entries);

      if free.is_empty() {
         self
            .desk
            .warn("Give to", &format!("every {kind} has logic already"));
         return;
      }

      let question = format!("The {kind} that gets {name}'s logic:");
      self
         .desk
         .ask_choice(GIVE_LOGIC, "Give logic to", &question, &free, false);
   }

   fn text_given(&mut self, text: &str) {
      let Some(file) = self.text.file.clone().filter(|_| text != self.text.text) else {
         return;
      };
      self.desk.edit(TEXT_LABEL, |project| {
         project.set_source_text(&file, text, TEXT_LABEL)
      });

      // The text may have renamed the owner: then the first one of the source is shown.
      let rows = self.desk.project.logic_owners(None).unwrap_or_default();
      let is_gone = |(kind, name): &Owner| {
         let had_logic = self.owners.owner(kind, name).is_some();
         had_logic && !rows.iter().any(|row| (&row.kind, &row.name) == (kind, name))
      };

      if !rows.is_empty() && self.owner.as_ref().is_some_and(is_gone) {
         let first = rows.into_iter().find(|row| row.file == file);
         self.owner = first.map(|row| (row.kind, row.name));
         self.handler = None;
         self.blocks.clear();
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   fn owner_input(&mut self, id: &str) {
      let reference = self.reference().unwrap_or_default();

      match (id, self.owner.clone()) {
         (ADD_LOGIC, Some((kind, name))) => {
            self.desk.edit("Add logic", |project| {
               project.add_owner(&kind, &name, None, "Add logic")
            });
         }
         (REMOVE_LOGIC, _) if self.is_usable => {
            self.desk.edit("Remove logic", |project| {
               project.remove_owner(&reference, "Remove logic")
            });
         }
         (GIVE_LOGIC, _) => self.ask_who_gets_it(),
         _ => {}
      }
   }
}

impl Panel for EffectsPanel {
   fn id(&self) -> &'static str {
      EFFECTS_PANEL
   }

   fn title(&self) -> String {
      "Effects".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      let source = self
         .text
         .file
         .as_ref()
         .and_then(|file| self.desk.project.effect_source(file).ok());
      Some(source.unwrap_or_else(|| self.desk.own_document().clone()))
   }

   fn refresh(&mut self) {
      let now = (self.desk.project.revisions(), self.owner.clone());

      if self.seen.as_ref() != Some(&now) {
         self.read();
         self.seen = Some(now);
      }

      self.follow_blocks();
      self.read_budget();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "effects.split",
         vec![self.owners_side(), self.handlers_side(), self.editor_side()],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.owners.input(id, &input) || self.picker.input(id, &input) {
         return;
      }

      let scene = BlockScene {
         tree: self.tree.as_ref(),
         is_usable: self.is_usable,
         words: &self.words,
      };

      if let Some(deed) = self.blocks.input(&scene, id, &input) {
         if let BlockDeed::Change(label, change) = deed {
            self.change_tree(&label, change);
         } else if let Some(handler) = self.blocks.handler().filter(|own| Some(*own) != self.handler) {
            self.handler = Some(handler);
            self.show_member();
         }

         return;
      }

      match (id, &input) {
         (OWNERS, Input::Value(reference)) => {
            if let (Some(kind), name) = split_owner(reference) {
               self.pick_owner((kind.to_string(), name.to_string()));
            }
         }
         (HANDLERS, Input::Value(at)) => {
            if let Ok(at) = at.parse() {
               self.pick_handler(at);
            }
         }
         (ADD_HANDLER, _) => self.add_handler(),
         (SET_HOOK, _) => self.set_hook(),
         (REMOVE_HANDLER, _) => self.remove_handler(),
         (HANDLER_UP | HANDLER_DOWN, _) => self.move_handler(id == HANDLER_DOWN),
         (PER_FOE, _) => self.change_per_foe(input.flag()),
         (VIEW, Input::Value(view)) => self.view = if view == TEXT_TAB { TEXT_TAB } else { BLOCKS_TAB },
         (SOURCE, Input::Value(text)) => self.text_given(text),
         (DIAGNOSTICS, Input::ActivateRow(at)) => self.show_diagnostic(at.parse().unwrap_or_default()),
         (GO_TO, _) => {
            let first = self.diagnostics.iter().position(|own| own.code == SYNTAX);
            first.into_iter().for_each(|first| self.show_diagnostic(first));
         }
         _ => self.owner_input(id),
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let (Some(new), Some((kind, _))) = (
         answer.name("name").filter(|_| id == GIVE_LOGIC),
         self.owner.clone(),
      ) else {
         return;
      };
      let reference = self.reference().unwrap_or_default();
      let given = self.desk.edit("Rename logic", |project| {
         project.rename_owner(&reference, new, "Rename logic")
      });

      if given.is_some() {
         self.owner = Some((kind, new.to_string()));
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      self.refresh();

      if let Some((owner, file, line, column)) = read_place(what) {
         let is_there = self.choose_owner(owner);

         if is_there {
            self.refresh();
            self.show_place(file, line, column.max(1));
         }

         return is_there;
      }

      self.choose_owner(what)
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      if id == SOURCE {
         return complete_word(&self.text.words, text, cursor);
      }

      self.blocks.complete(id, text, cursor).unwrap_or_default()
   }

   fn cursor_moved(&mut self, id: &str, cursor: usize) {
      self.blocks.cursor_moved(id, cursor);
   }
}
