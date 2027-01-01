//! A battle to edit: its content, its structure, its ruleset and its effect sources as documents, with the files
//! that follow its renames.

use std::cell::{Ref, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use super::bench::SCENARIO_SCHEMA;
use super::blank::{new_battle, new_ruleset, new_structure};
use super::compiling::Compiled;
use super::effect_checks::LogicCheck;
use super::effect_sources::ParsedTexts;
use super::kinds::Kind;
use super::renames::RenameFollower;
use super::script_names::KnownNames;
use crate::compilers::battle::manifest::{
   BATTLE_SCHEMA, STRUCTURE_KEY, STRUCTURE_KEYS, STRUCTURE_SCHEMA, is_structure_key, split_manifest,
   structure_file_for, system_reason,
};
use crate::compilers::manifest_paths::{is_absolute, resolved};
use crate::compilers::ruleset::contract::SCHEMA as RULESET_SCHEMA;
use crate::documents::{Document, DocumentRef, EFFECT_SOURCE_SCHEMA, Owner, Workspace};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, Layout, repr, repr_text};
use crate::refuse;

/// File name of a new battle's structure.
pub const STRUCTURE_FILE: &str = "structure.json";

/// File name of a new battle's ruleset.
pub const RULESET_FILE: &str = "ruleset.json";

/// The key that lists a battle's effect sources.
pub const EFFECTS_KEY: &str = "effects";

/// How the names of effect sources end.
pub const EFFECT_SUFFIX: &str = ".ceffect";

/// How files that are split are written.
const SPLIT_LAYOUT: Layout = Layout {
   indent: Some(1),
   ascii: false,
};

/// Ends the names of the files a split writes before it renames them.
const MIGRATION_SUFFIX: &str = ".migrating";

/// A battle's documents. The content and the structure are partners: a step of one is a step of both. Edits made
/// inside a step of theirs, in any document, are undone with it.
pub struct BattleProject {
   battle: DocumentRef,
   ruleset: DocumentRef,
   structure: DocumentRef,
   effects: RefCell<IndexMap<String, DocumentRef>>,
   scenarios: RefCell<IndexMap<PathBuf, DocumentRef>>,
   followers: RefCell<IndexMap<PathBuf, DocumentRef>>,
   workspace: Option<Rc<Workspace>>,
   /// Holds the documents in the workspace.
   owner: Rc<Owner>,
   pub(super) compiled: RefCell<HashMap<Option<String>, Compiled>>,
   pub(super) rename_followers: RefCell<Vec<RenameFollower>>,
   pub(super) script_names: RefCell<Option<KnownNames>>,
   pub(super) parsed: RefCell<ParsedTexts>,
   pub(super) logic_check: RefCell<Option<(Vec<u64>, Rc<LogicCheck>)>>,
}

/// A full path as the messages show it, where Python's path joining drops "." parts.
fn shown(path: &Path) -> String {
   path.components().collect::<PathBuf>().display().to_string()
}

fn file_name(path: &Path) -> String {
   path
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned()
}

/// The file a key of the battle names.
fn named_file(battle: &DocumentRef, relative: Option<&Json>, what: &str) -> Outcome<PathBuf> {
   let is_fine = |path: &&str| !path.trim().is_empty() && !is_absolute(path);

   match relative.and_then(Json::as_text).filter(is_fine) {
      Some(relative) => Ok(resolved(&battle.folder().join(relative))),
      None => refuse!(
         "{}: {what} must be a path relative to it, got {}",
         file_name(battle.path()),
         repr(relative.unwrap_or(&Json::Null))
      ),
   }
}

/// Opens documents, through the game's workspace when there is one.
struct Opener<'a> {
   workspace: Option<&'a Rc<Workspace>>,
   owner: Rc<Owner>,
}

impl Opener<'_> {
   fn open_with(
      &self,
      path: &Path,
      schema: &str,
      opener: impl FnOnce(&Path) -> Outcome<DocumentRef>,
   ) -> Outcome<DocumentRef> {
      match self.workspace {
         Some(workspace) => workspace.open_with(path, schema, &self.owner, opener),
         None => opener(path),
      }
   }

   fn open(&self, path: &Path, schema: &str) -> Outcome<DocumentRef> {
      self.open_with(path, schema, |path| Document::open(path, schema))
   }

   /// A document whose file may not exist yet.
   fn open_or_start(&self, path: &Path, schema: &str, start: impl FnOnce() -> Json) -> Outcome<DocumentRef> {
      self.open_with(path, schema, |path| {
         if path.exists() {
            return Document::open(path, schema);
         }

         let document = Document::new(start(), path, schema)?;
         document.mark_unsaved();
         Ok(document)
      })
   }

   fn effect_source(&self, path: &Path) -> Outcome<DocumentRef> {
      self.open_with(path, EFFECT_SOURCE_SCHEMA, |path| {
         if path.exists() {
            return Document::open_text(path);
         }

         let document = Document::new_text("", path)?;
         document.mark_unsaved();
         Ok(document)
      })
   }
}

/// The structure keys a battle of the old single form holds itself.
fn inline_structure_keys(battle: &Json) -> Vec<&'static str> {
   STRUCTURE_KEYS.into_iter().filter(|key| battle.has(key)).collect()
}

/// The structure's file next to a battle that is split.
fn split_target(path: &Path) -> PathBuf {
   let path = resolved(path);
   path.with_file_name(structure_file_for(&file_name(&path)))
}

/// Opens the effect sources a battle lists.
fn open_effects(
   battle: &DocumentRef,
   opener: &Opener<'_>,
   at: &str,
) -> Outcome<IndexMap<String, DocumentRef>> {
   let listed = battle
      .data()
      .get(EFFECTS_KEY)
      .cloned()
      .unwrap_or(Json::Array(Vec::new()));
   let Some(listed) = listed.as_array() else {
      refuse!("{at}: {EFFECTS_KEY} must list effect sources (paths ending in {EFFECT_SUFFIX})");
   };
   let mut effects = IndexMap::new();

   for relative in listed {
      let path = named_file(battle, Some(relative), EFFECTS_KEY)?;
      let relative = relative.as_text().unwrap_or_default();

      if !relative.ends_with(EFFECT_SUFFIX) {
         refuse!(
            "{at}: effect sources end in {EFFECT_SUFFIX}, got {}",
            repr_text(relative)
         );
      }

      if effects.contains_key(relative) {
         refuse!("{at}: {relative} is listed twice");
      }

      effects.insert(relative.to_string(), opener.effect_source(&path)?);
   }

   Ok(effects)
}

impl BattleProject {
   /// Opens a battle with the files it names. Those that do not exist yet are started; saving writes them. In a
   /// game, its workspace shares the documents with the other pages.
   pub fn open(path: &Path, workspace: Option<&Rc<Workspace>>) -> Outcome<Rc<Self>> {
      let opener = Opener {
         workspace,
         owner: Rc::default(),
      };
      let at = shown(path);
      let battle = opener.open(path, BATTLE_SCHEMA)?;
      let named_ruleset = battle.data().text("ruleset").map(str::to_string);
      let Some(ruleset) = named_ruleset else {
         refuse!("{at}: ruleset must name a {RULESET_SCHEMA} file");
      };
      let ruleset = resolved(&battle.folder().join(ruleset));
      let ruleset = opener.open_or_start(&ruleset, RULESET_SCHEMA, new_ruleset)?;
      let named = battle.data().given(STRUCTURE_KEY).cloned();
      let Some(named) = named else {
         let inline = inline_structure_keys(&battle.data());

         if !inline.is_empty() {
            let name = file_name(battle.path());
            refuse!(
               "{name}: single-file battle data (the structure keys {} are inline); split it into {name} + {} \
                (capsule-studio battle {} split) to open it",
               inline.join(", "),
               file_name(&split_target(battle.path())),
               battle.path().display()
            );
         }

         refuse!("{at}: {STRUCTURE_KEY} must name a {STRUCTURE_SCHEMA} file");
      };
      let structure = named_file(&battle, Some(&named), STRUCTURE_KEY)?;
      let start = || Json::object([("schema", STRUCTURE_SCHEMA.into())]);
      let structure = opener.open_or_start(&structure, STRUCTURE_SCHEMA, start)?;
      let effects = open_effects(&battle, &opener, &at)?;
      Ok(Self::of(
         [battle, ruleset, structure],
         effects,
         workspace,
         opener.owner,
      ))
   }

   fn of(
      [battle, ruleset, structure]: [DocumentRef; 3],
      effects: IndexMap<String, DocumentRef>,
      workspace: Option<&Rc<Workspace>>,
      owner: Rc<Owner>,
   ) -> Rc<Self> {
      battle.set_partners(std::slice::from_ref(&structure));
      structure.set_partners(std::slice::from_ref(&battle));

      for document in [&battle, &ruleset, &structure] {
         document.group_edits();
      }

      Rc::new(Self {
         battle,
         ruleset,
         structure,
         effects: RefCell::new(effects),
         scenarios: RefCell::default(),
         followers: RefCell::default(),
         workspace: workspace.cloned(),
         owner,
         compiled: RefCell::default(),
         rename_followers: RefCell::default(),
         script_names: RefCell::default(),
         parsed: RefCell::default(),
         logic_check: RefCell::default(),
      })
   }

   /// Writes a new battle from the Blank template and opens it.
   pub fn create(path: &Path, name: &str) -> Outcome<Rc<Self>> {
      let folder = path.parent().unwrap_or(Path::new(""));
      let (ruleset, structure) = (folder.join(RULESET_FILE), folder.join(STRUCTURE_FILE));

      if let Some(file) = [path, &structure, &ruleset]
         .into_iter()
         .find(|file| file.exists())
      {
         refuse!("{} already exists", shown(file));
      }

      let mut battle = new_battle();
      battle.set("id", name);
      let battle = Document::new(battle, path, BATTLE_SCHEMA)?;
      let structure = Document::new(new_structure(), &structure, STRUCTURE_SCHEMA)?;
      let ruleset = Document::new(new_ruleset(), &ruleset, RULESET_SCHEMA)?;

      for document in [&structure, &ruleset, &battle] {
         document.save()?;
      }

      Ok(Self::of(
         [battle, ruleset, structure],
         IndexMap::new(),
         None,
         Rc::default(),
      ))
   }

   /// The content: `capsule.battle/1`.
   pub fn battle(&self) -> &DocumentRef {
      &self.battle
   }

   /// The ruleset.
   pub fn ruleset(&self) -> &DocumentRef {
      &self.ruleset
   }

   /// The structure: `capsule.structure/1`.
   pub fn structure(&self) -> &DocumentRef {
      &self.structure
   }

   /// The effect sources by their paths from the battle, in the order of the battle's list. One added in a step that
   /// was undone is not among them.
   pub fn effects(&self) -> IndexMap<String, DocumentRef> {
      let known = self.effects.borrow();
      let battle = self.battle.data();
      let listed = battle.entries(EFFECTS_KEY).iter().filter_map(Json::as_text);
      let source = |relative: &str| Some((relative.to_string(), known.get(relative)?.clone()));
      listed.filter_map(source).collect()
   }

   /// Starts an effect source and lists it, inside a step of the battle; saving writes it.
   pub fn add_effect_source(&self, relative: &str) -> Outcome<()> {
      let path = resolved(&self.battle.folder().join(relative));
      let document = Document::new_text("", &path)?;
      document.mark_unsaved();
      self
         .battle
         .amend(|data| data.list_or_new(EFFECTS_KEY).push(relative.into()));
      self.effects.borrow_mut().insert(relative.to_string(), document);
      Ok(())
   }

   /// An effect source.
   pub fn effect_source(&self, relative: &str) -> Outcome<DocumentRef> {
      let effects = self.effects();
      effects.get(relative).cloned().ok_or_else(|| {
         let known = effects.keys().map(String::as_str).collect::<Vec<_>>().join(", ");
         let known = if known.is_empty() { "none" } else { &known };
         StudioError::new(format!(
            "no effect source {} (sources: {known})",
            repr_text(relative)
         ))
      })
   }

   /// The game's documents, when the battle is part of an open game.
   pub fn workspace(&self) -> Option<&Rc<Workspace>> {
      self.workspace.as_ref()
   }

   /// What holds the battle's documents in the workspace.
   pub fn owner(&self) -> &Rc<Owner> {
      &self.owner
   }

   /// The document that holds a key.
   pub fn part_of(&self, key: &str) -> &DocumentRef {
      if is_structure_key(key) {
         &self.structure
      } else {
         &self.battle
      }
   }

   /// The value of a key, from the document that holds it.
   pub fn value(&self, key: &str) -> Option<Ref<'_, Json>> {
      Ref::filter_map(self.part_of(key).data(), |data| data.get(key)).ok()
   }

   /// The entries of a list, from the document that holds it; none when it is no list.
   pub fn list(&self, key: &str) -> Ref<'_, [Json]> {
      Ref::map(self.part_of(key).data(), |data| data.entries(key))
   }

   /// Changes the document that holds a key, inside a step of the battle.
   pub fn amend<T>(&self, key: &str, changes: impl FnOnce(&mut Json) -> T) -> T {
      self.part_of(key).amend(changes)
   }

   /// Runs edits of the battle as one undo step; they are taken back when they are refused.
   pub fn step<T>(&self, label: &str, changes: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      self.battle.step(label, changes)
   }

   /// The names of a kind's entries; "?" for one without a name.
   pub fn names(&self, kind: Kind) -> Vec<String> {
      let entries = self.list(kind.key());
      let objects = entries.iter().filter(|entry| entry.as_object().is_some());
      objects
         .map(|entry| entry.get("name").map_or("?".to_string(), json::plain))
         .collect()
   }

   /// The names of the growths.
   pub fn growth_names(&self) -> Vec<String> {
      let growth = self.value("growth");
      let growths = growth
         .iter()
         .flat_map(|growth| growth.as_object().into_iter().flatten());
      growths.map(|(name, _)| name.clone()).collect()
   }

   /// The battle's own documents: content, ruleset, structure, effect sources.
   pub fn documents(&self) -> Vec<DocumentRef> {
      let own = [&self.battle, &self.ruleset, &self.structure].map(Clone::clone);
      own.into_iter().chain(self.effects().values().cloned()).collect()
   }

   /// A bench scenario, opened once.
   pub fn scenario(&self, path: &Path) -> Outcome<DocumentRef> {
      let file = resolved(path);

      if let Some(open) = self.scenarios.borrow().get(&file) {
         return Ok(open.clone());
      }

      let document = match &self.workspace {
         Some(workspace) => workspace.open(&file, SCENARIO_SCHEMA, &self.owner),
         None => Document::open(&file, SCENARIO_SCHEMA),
      };
      let document =
         document.map_err(|e| StudioError::new(format!("{}: {}", file_name(&file), e.message())))?;
      self.scenarios.borrow_mut().insert(file, document.clone());
      Ok(document)
   }

   /// Holds a scenario that was just made; gives the document to use for it.
   pub(super) fn keep_scenario(&self, scenario: DocumentRef) -> DocumentRef {
      let file = resolved(scenario.path());
      let scenario = match &self.workspace {
         Some(workspace) => {
            // One that was deleted beside the editor is not the new one.
            workspace.forget(&file, &self.owner);
            workspace.adopt(scenario, &self.owner)
         }
         None => scenario,
      };
      self.scenarios.borrow_mut().insert(file, scenario.clone());
      scenario
   }

   /// The scenarios opened so far.
   pub fn open_scenarios(&self) -> Vec<DocumentRef> {
      self.scenarios.borrow().values().cloned().collect()
   }

   /// A document of the game that a rename may change: one of the battle's own, or a follower.
   pub fn game_document(&self, path: &Path, schema: &str) -> Outcome<DocumentRef> {
      let file = resolved(path);
      let own = self
         .documents()
         .into_iter()
         .find(|document| resolved(document.path()) == file);
      own.map_or_else(|| self.follower(&file, schema), Ok)
   }

   /// Another file of the game that follows the battle's renames, opened once.
   pub fn follower(&self, path: &Path, schema: &str) -> Outcome<DocumentRef> {
      let file = resolved(path);

      if let Some(open) = self.followers.borrow().get(&file) {
         return Ok(open.clone());
      }

      let document = match &self.workspace {
         Some(workspace) => workspace.open(&file, schema, &self.owner)?,
         None => Document::open(&file, schema)?,
      };
      self.followers.borrow_mut().insert(file, document.clone());
      Ok(document)
   }

   /// Every document the battle's edits can change.
   pub fn edited_documents(&self) -> Vec<DocumentRef> {
      let mut documents = self.documents();
      documents.extend(self.open_scenarios());
      documents.extend(self.followers.borrow().values().cloned());
      documents
   }

   /// Whether something is unsaved.
   pub fn is_dirty(&self) -> bool {
      self.edited_documents().iter().any(|document| document.is_dirty())
   }

   /// Writes every document with changes.
   pub fn save_all(&self) -> Outcome<()> {
      let unsaved = self
         .edited_documents()
         .into_iter()
         .filter(|document| document.is_dirty());
      unsaved.into_iter().try_for_each(|document| document.save())
   }
}

/// What [`split`] would do for a battle of the old single form: the structure keys it holds and the name of the file
/// they would go to. Nothing for any other file.
pub fn split_needed(path: &Path) -> Option<(Vec<&'static str>, String)> {
   let battle = json::load(path).ok()?;
   let inline = inline_structure_keys(&battle);
   let is_old = !inline.is_empty() && battle.given(STRUCTURE_KEY).is_none();
   is_old.then(|| (inline, file_name(&split_target(path))))
}

/// Splits a battle of the old single form into its content and its structure. Gives the structure's file and the
/// keys that move; only checks when nothing should be written.
pub fn split(path: &Path, is_check: bool) -> Outcome<(PathBuf, Vec<String>)> {
   let at = shown(path);
   let text = std::fs::read_to_string(path)
      .map_err(|e| StudioError::new(format!("{at}: cannot read ({})", system_reason(&e))))?;
   let merged =
      json::parse(&text).map_err(|e| StudioError::new(format!("{at}: invalid JSON ({})", e.message())))?;
   let name = structure_file_for(&file_name(path));
   let (battle, structure) =
      split_manifest(&merged, &name).map_err(|e| StudioError::new(format!("{at}: {}", e.message())))?;
   let target = path.with_file_name(&name);

   if target.exists() {
      refuse!("{at}: {} exists already; nothing written", shown(&target));
   }

   if !is_check {
      write_together(&[(&target, &structure), (path, &battle)])?;
   }

   let moved = structure.as_object().into_iter().flatten();
   let moved = moved
      .map(|(key, _)| key.clone())
      .filter(|key| is_structure_key(key));
   Ok((resolved(&target), moved.collect()))
}

/// Writes files so that a failure leaves the old ones: first under other names, then renamed.
fn write_together(files: &[(&Path, &Json)]) -> Outcome<()> {
   let waiting = |path: &Path| path.with_file_name(format!(".{}{MIGRATION_SUFFIX}", file_name(path)));
   let forget = |paths: &[(&Path, &Json)]| {
      for (path, _) in paths {
         // A file that was never written is no problem here.
         let _ = std::fs::remove_file(waiting(path));
      }
   };

   for (path, data) in files {
      if let Err(problem) = std::fs::write(waiting(path), SPLIT_LAYOUT.format(data) + "\n") {
         forget(files);
         refuse!(
            "{}: cannot write ({}); nothing written",
            shown(path),
            system_reason(&problem)
         );
      }
   }

   for (at, (path, _)) in files.iter().enumerate() {
      if let Err(problem) = std::fs::rename(waiting(path), path) {
         forget(&files[at..]);
         let done: Vec<String> = files[..at].iter().map(|(path, _)| shown(path)).collect();
         let done = if done.is_empty() {
            "nothing".to_string()
         } else {
            done.join(", ")
         };
         refuse!(
            "{}: cannot write ({}); written before it: {done}",
            shown(path),
            system_reason(&problem)
         );
      }
   }

   Ok(())
}
