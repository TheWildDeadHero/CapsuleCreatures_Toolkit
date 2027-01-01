//! The Audio page: the tabs for the game's audio manifest, its menu, and what the build finds wrong with it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::Tab;
use super::instruments_tab::InstrumentsTab;
use super::midi_tab::MidiTab;
use super::samples_tab::SamplesTab;
use super::songs_tab::SongsTab;
use super::sounds_tab::SoundsTab;
use crate::audio::AudioManifest;
use crate::audio::previews::Target;
use crate::compilers::audio::checks::AUDIO_SCHEMA;
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::documents::{Document, DocumentRef, Owner, data_paths};
use crate::error::Outcome;
use crate::studio::GameRef;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind, MenuItem, Row, Tone};
use crate::studio::native::Part;
use crate::studio::notebook::Notebook;
use crate::studio::page::{Answer, Ask, AskKind, Page, SoundChange};
use crate::studio::plugins::{AUDIO_HOST, tabs_for};

/// The project manifest's key of the audio manifest.
const AUDIO_KEY: &str = "audio";

/// Where a new game's audio manifest goes, relative to the game's folder.
const NEW_MANIFEST: &str = "audio/audio.json";

/// What the page's own menu entries and questions start with; the tabs' names never do.
const NEW: &str = "audio.new";
const OPEN: &str = "audio.open";
const SAVE_AS: &str = "audio.save_as";
const CHECK: &str = "audio.check";
const BUILD: &str = "audio.build";
const SHOW_FOLDER: &str = "audio.folder";
const CREATE: &str = "audio.create";
const SETTLE: &str = "audio.settle";

const CREATE_TITLE: &str = "Create an audio manifest";

const NO_MANIFEST_HEADING: &str = "This game has no audio manifest yet";
const NO_MANIFEST_TEXT: &str = "Open a game's audio manifest (audio.json, capsule.audio/1) to play its songs, edit its \
                                instruments and samples, import WAV and MIDI files and test its sound effects, or \
                                create a new one in the game (audio/audio.json).";

const ALL_WELL: &str = "No problems (format.py): the build's audio compiler takes this manifest";

/// The names manifests have.
const PATTERNS: [&str; 1] = ["*.json"];

/// Milliseconds after a change until the manifest is checked again.
const CHECK_DELAY: u64 = 250;

/// What waits until unsaved changes are settled.
#[derive(Clone, Debug)]
enum Next {
   New(PathBuf),
   Open(PathBuf),
}

/// An open manifest.
struct OpenManifest {
   audio: Rc<AudioManifest>,
   owner: Rc<Owner>,
}

/// What the build finds wrong, as far as it is known.
#[derive(Default)]
struct Verdict {
   problems: Vec<String>,
   /// The revision of the manifest it is of.
   revision: Option<u64>,
   /// When the manifest was first seen changed.
   since: Option<u64>,
}

/// The Audio page.
pub struct AudioPage {
   game: GameRef,
   tabs: Notebook,
   manifest: Option<OpenManifest>,
   verdict: Verdict,
   /// Why the manifest the game names cannot be shown.
   problem: Option<String>,
   next: Option<Next>,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
   /// What the sound of tabs that are gone does.
   sound: Option<SoundChange>,
   opened: Option<PathBuf>,
}

fn notebook(tabs: Vec<Box<dyn Page>>) -> Notebook {
   Notebook::new("audio", "Audio", tabs)
}

impl AudioPage {
   /// The page for a game: with the manifest its project names.
   pub fn new(game: &GameRef) -> Self {
      let mut page = Self {
         game: Rc::clone(game),
         tabs: notebook(Vec::new()),
         manifest: None,
         verdict: Verdict::default(),
         problem: None,
         next: None,
         changes: 0,
         status: None,
         ask: None,
         sound: None,
         opened: None,
      };
      page.open_named();
      page
   }

   /// Opens the manifest the game names, if it names one.
   fn open_named(&mut self) {
      let Some(path) = self.game.named_file(AUDIO_KEY) else {
         return;
      };

      if let Err(problem) = self.open(&path) {
         self.problem = Some(format!("{}: {problem}", path.display()));
      }
   }

   fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask = Some(Ask::tell(title, problem));
   }

   fn document(&self) -> Option<&DocumentRef> {
      self.manifest.as_ref().map(|open| &open.audio.document)
   }

   // -- manifests ----------------------------------------------------------------------------------------------------

   fn open(&mut self, path: &Path) -> Outcome<()> {
      let owner: Rc<Owner> = Rc::default();
      let document = self
         .game
         .workspace()
         .open_with(path, AUDIO_SCHEMA, &owner, |path| {
            Document::open_named_keeping_layout(path, AUDIO_SCHEMA)
         })?;
      self.attach(document, owner);
      Ok(())
   }

   /// Shows a manifest. What only the old one held is closed; its changes were saved or given up before.
   fn attach(&mut self, document: DocumentRef, owner: Rc<Owner>) {
      let front = self.tabs.current().map(str::to_string);
      self.tabs.hidden();
      self.sound = self.tabs.take_sound().or(self.sound.take());
      // The page's revision must not fall with the old tabs gone.
      self.changes += self.tabs.revision() + 1;

      let audio = Rc::new(AudioManifest::new(document));
      let mut tabs: Vec<Box<dyn Page>> = vec![
         Box::new(Tab::new(SongsTab::new(&audio))),
         Box::new(Tab::new(InstrumentsTab::new(&audio))),
         Box::new(Tab::new(SamplesTab::new(&audio))),
         Box::new(Tab::new(MidiTab::new(&audio))),
         Box::new(Tab::new(SoundsTab::new(&audio))),
      ];
      tabs.extend(tabs_for(&self.game, &[AUDIO_HOST]));
      self.tabs = notebook(tabs);

      if let Some(front) = front {
         self.tabs.show(&front);
      }

      self.problem = None;
      self.verdict = Verdict::default();

      if let Some(old) = self.manifest.replace(OpenManifest { audio, owner }) {
         self.game.workspace().release(&old.owner);
      }
   }

   /// Shows a document that was made here.
   fn take_in(&mut self, document: DocumentRef) {
      let owner: Rc<Owner> = Rc::default();

      // A manifest already open under this name gives way.
      if let Some(old) = &self.manifest
         && old.audio.document.path() == document.path()
      {
         self.game.workspace().release(&old.owner);
      }

      let document = self.game.workspace().adopt(document, &owner);
      self.attach(document, owner);
   }

   /// Makes a manifest and writes it at once: what is taken in needs its folder.
   fn make(&mut self, path: &Path) -> Outcome<()> {
      let audio = AudioManifest::create(&resolved(path))?;
      audio.document.save()?;
      self.take_in(audio.document);
      Ok(())
   }

   /// Makes a manifest in the game and names it in the project.
   fn create(&mut self) -> Outcome<()> {
      let game = Rc::clone(&self.game);
      let (Some(project), Some(folder)) = (game.project(), game.folder()) else {
         return Ok(());
      };
      let path = game
         .named_file(AUDIO_KEY)
         .unwrap_or_else(|| folder.join(NEW_MANIFEST));

      if !path.exists() {
         AudioManifest::create(&path)?.document.save()?;
      }

      let relative = relative_to_folder(&path, folder);
      project.edit(CREATE_TITLE, |data| {
         data.set(AUDIO_KEY, relative.as_str());
         Ok(())
      })?;
      project.save()?;
      self.open(&path)?;
      self.say(format!("{AUDIO_KEY}: {relative}"));
      Ok(())
   }

   /// Goes on at once, or asks about unsaved changes first.
   fn settle(&mut self, next: Next) {
      if !self.is_dirty() {
         self.go_on(next);
         return;
      }

      let question = Element::text("text", "Save changes first?");
      let ask = Ask::form(SETTLE, "Unsaved changes", "Save", vec![question]);
      self.ask = Some(ask.or("Don't save"));
      self.next = Some(next);
   }

   fn go_on(&mut self, next: Next) {
      // Opened again, the manifest is read from its file: changes that were given up are not found there.
      if let (Next::Open(path), Some(old)) = (&next, &self.manifest)
         && *old.audio.document.path() == resolved(path)
      {
         self.game.workspace().release(&old.owner);
      }

      let (title, done) = match &next {
         Next::New(path) => ("New audio manifest", self.make(path)),
         Next::Open(path) => ("Open audio manifest", self.open(path)),
      };

      if let Err(problem) = done {
         self.warn(title, problem.message());
      }
   }

   fn settled(&mut self, answer: &Answer) {
      let Some(next) = self.next.take() else {
         return;
      };

      match answer {
         Answer::Accept(_) => match self.save() {
            Ok(()) => self.go_on(next),
            Err(problem) => self.warn("Save", problem.message()),
         },
         Answer::Other => self.go_on(next),
         Answer::Cancel => {}
      }
   }

   /// Writes the manifest under another name; its data files go along when the folder differs.
   fn save_as(&mut self, path: &Path) -> Outcome<()> {
      let Some(old) = self.document().cloned() else {
         return Ok(());
      };
      let path = resolved(path);

      if old.path() == path {
         return self.save();
      }

      let files = data_paths(&old.data());
      let document = old.moved_to(&path);

      if document.folder() != old.folder() {
         for file in files {
            let is_known = document.imported_files().get(&file).is_some();

            if !is_known && let Ok(bytes) = std::fs::read(old.folder().join(&file)) {
               document.imported_files().add(&file, bytes);
            }
         }
      }

      if let Err(problem) = document.save() {
         // The history and what was taken in go back to the old name.
         let back = document.moved_to(old.path());
         self.take_in(back);
         return Err(problem);
      }

      self.take_in(document);
      self.say(format!("Saved {}", path.display()));
      Ok(())
   }

   // -- the menu -----------------------------------------------------------------------------------------------------

   /// Finds what is wrong now.
   fn check(&mut self) {
      let Some(open) = &self.manifest else {
         return;
      };
      let revision = open.audio.document.revision();
      self.verdict = Verdict {
         problems: open.audio.problems(),
         revision: Some(revision),
         since: None,
      };
      self.changes += 1;
   }

   fn check_now(&mut self) {
      if let Some(open) = &self.manifest {
         // The data files may have changed.
         open.audio.forget_problems();
         self.check();
         self.say(match self.verdict.problems.len() {
            0 => "No problems".to_string(),
            count => format!("{count} problems"),
         });
      }
   }

   /// The renderer is part of this program: what is left to build is the table it plays from.
   fn build(&mut self) {
      if let Some(open) = &self.manifest {
         let line = match open.audio.try_table(Target::Preview, &|_, _| {}) {
            Ok(()) => "The renderer is part of this program: nothing else to build".to_string(),
            Err(problem) => format!("Build failed: {problem}"),
         };
         self.say(line);
      }
   }

   fn show_folder(&mut self) {
      if let Some(open) = &self.manifest {
         let folder = open.audio.cache_folder();
         // It is there once something was rendered; a folder that cannot be made is told by the desktop.
         let _ = std::fs::create_dir_all(&folder);
         self.say(format!("Render folder: {}", folder.display()));
         self.opened = Some(folder);
      }
   }

   /// Runs an entry of the Audio menu, or a button of the page without a manifest. Tells whether it is one.
   fn own_command(&mut self, id: &str) -> bool {
      let path = |kind: AskKind, title: &str| Some(Ask::path(id, kind, title, &PATTERNS));

      match id {
         NEW => {
            let ask = path(AskKind::SaveFile, "New audio manifest");
            self.ask = ask.map(|ask| ask.starting("audio.json"));
         }
         OPEN => self.ask = path(AskKind::OpenFile, "Open audio manifest"),
         SAVE_AS => {
            let ask = path(AskKind::SaveFile, "Save audio manifest as");
            self.ask = ask.map(|ask| ask.starting("audio.json"));
         }
         CHECK => self.check_now(),
         BUILD => self.build(),
         SHOW_FOLDER => self.show_folder(),
         CREATE => {
            if let Err(problem) = self.create() {
               self.warn(CREATE_TITLE, problem.message());
            }
         }
         _ => return false,
      }

      self.changes += 1;
      true
   }

   /// Takes the answer to a question of the page itself. Tells whether it was one.
   fn own_answer(&mut self, id: &str, answer: &Answer) -> bool {
      let path = answer.name("path").map(PathBuf::from);

      match (id, path) {
         (NEW, Some(path)) => self.settle(Next::New(path)),
         (OPEN, Some(path)) => self.settle(Next::Open(path)),
         (SAVE_AS, Some(path)) => {
            if let Err(problem) = self.save_as(&path) {
               self.warn("Save as", problem.message());
            }
         }
         (SETTLE, _) => self.settled(answer),
         (NEW | OPEN | SAVE_AS, None) => {}
         _ => return false,
      }

      self.changes += 1;
      true
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn empty_page(&self) -> Element {
      let mut elements = match &self.problem {
         Some(problem) => vec![Element::problem("no_manifest_problem", problem)],
         None => vec![
            Element::heading("no_manifest_heading", NO_MANIFEST_HEADING),
            Element::text("no_manifest_text", NO_MANIFEST_TEXT),
         ],
      };
      let is_missing = self.game.named_file(AUDIO_KEY).is_none_or(|file| !file.exists());
      elements.push(Element::group(
         Kind::Row,
         "no_manifest_buttons",
         vec![
            Element::button(CREATE, CREATE_TITLE, "").when(self.game.project().is_some() && is_missing),
            Element::button(OPEN, "Open audio manifest...", ""),
         ],
      ));
      Element::group(Kind::Column, "no_manifest", elements)
   }

   fn problem_list(&self) -> Element {
      let problems = &self.verdict.problems;

      if self.verdict.revision.is_none() {
         return Element::note("audio.problems", "Checking the manifest...");
      }

      if problems.is_empty() {
         return Element::note("audio.problems", ALL_WELL);
      }

      let rows = problems.iter().enumerate();
      let rows = rows.map(|(at, problem)| {
         Row::new(at.to_string(), [problem.as_str()])
            .toned(Tone::Problem)
            .with_tip(problem)
      });
      let list = Element::rows("audio.problems", "", rows.collect());
      list.with_tip("What the engine's format.py finds in the manifest (the build refuses these)")
   }
}

impl Page for AudioPage {
   fn id(&self) -> &str {
      "audio"
   }

   fn title(&self) -> &str {
      "Audio"
   }

   fn revision(&self) -> u64 {
      self.changes + self.tabs.revision()
   }

   fn form(&self) -> Element {
      if self.manifest.is_none() {
         return self.empty_page();
      }

      Element::group(
         Kind::Column,
         "audio.page",
         vec![self.tabs.form(), self.problem_list()],
      )
      .growing()
   }

   fn parts(&self) -> Vec<Part> {
      if self.manifest.is_some() {
         self.tabs.parts()
      } else {
         Vec::new()
      }
   }

   fn front_part(&self) -> Option<String> {
      self.tabs.front_part().filter(|_| self.manifest.is_some())
   }

   fn front_form(&self) -> Element {
      if self.manifest.is_some() {
         let parts = vec![self.tabs.front_form(), self.problem_list()];
         Element::group(Kind::Column, "audio.page", parts).growing()
      } else {
         self.form()
      }
   }

   fn show_part(&mut self, id: &str) -> bool {
      self.tabs.show(id)
   }

   fn input(&mut self, id: &str, input: Input) {
      if !self.own_command(id) {
         self.tabs.input(id, input);
      }
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      self.tabs.canvas(id)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take().or_else(|| self.tabs.take_ask())
   }

   fn ask_follows(&self, id: &str, filled: &Answer) -> Vec<Element> {
      self.tabs.ask_follows(id, filled)
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if !self.own_answer(id, answer) {
         self.tabs.answer(id, answer);
      }
   }

   fn take_status(&mut self) -> Option<String> {
      let own = self.status.take();
      self.tabs.take_status().or(own)
   }

   fn shown(&mut self) {
      match &self.manifest {
         Some(open) => {
            // The data files may have changed meanwhile.
            open.audio.forget_problems();
            self.verdict.revision = self.verdict.revision.map(|_| u64::MAX);
         }
         None => self.open_named(),
      }

      self.changes += 1;
      self.tabs.shown();
   }

   fn hidden(&mut self) {
      self.tabs.hidden();
   }

   fn menus(&self) -> Vec<MenuItem> {
      let is_open = self.manifest.is_some();
      let entry = |id: &str, label: &str, enabled: bool| MenuItem::command(id, label, "", enabled);
      let own = vec![
         entry(NEW, "New audio manifest...", true),
         entry(OPEN, "Open audio manifest...", true),
         entry(SAVE_AS, "Save as...", is_open),
         MenuItem::line(),
         entry(CHECK, "Check manifest", is_open),
         entry(BUILD, "Build the renderer", is_open),
         entry(SHOW_FOLDER, "Show the render folder", is_open),
      ];
      vec![MenuItem::submenu("Audio", own)]
   }

   fn command(&mut self, id: &str) {
      self.own_command(id);
   }

   fn is_moving(&self) -> bool {
      let revision = self.document().map(|document| document.revision());
      (revision.is_some() && revision != self.verdict.revision) || self.tabs.is_moving()
   }

   fn tick(&mut self, now: u64) {
      let revision = self.document().map(|document| document.revision());

      if revision.is_some() && revision != self.verdict.revision {
         let since = *self.verdict.since.get_or_insert(now);

         if now.saturating_sub(since) >= CHECK_DELAY {
            self.check();
         }
      }

      self.tabs.tick(now);
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      self.sound.take().or_else(|| self.tabs.take_sound())
   }

   fn sound_failed(&mut self, problem: &str) {
      self.tabs.sound_failed(problem);
   }

   fn take_opened(&mut self) -> Option<PathBuf> {
      self.opened.take().or_else(|| self.tabs.take_opened())
   }

   fn file(&self) -> Option<PathBuf> {
      Some(self.document()?.path().to_path_buf())
   }

   fn is_dirty(&self) -> bool {
      self.tabs.is_dirty()
   }

   fn undo_label(&self) -> Option<String> {
      self.tabs.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.tabs.redo_label()
   }

   fn undo(&mut self) {
      self.tabs.undo();
   }

   fn redo(&mut self) {
      self.tabs.redo();
   }

   fn save(&mut self) -> Outcome<()> {
      // Every tab edits the one manifest.
      match self.document() {
         Some(document) if document.is_dirty() => document.save()?,
         _ => return Ok(()),
      }

      self.changes += 1;
      Ok(())
   }
}
