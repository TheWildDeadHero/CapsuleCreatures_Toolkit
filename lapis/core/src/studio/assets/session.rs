//! What the Assets page's tabs share: the manifest, the text tables and fonts it reaches, and what the game's build
//! says about every asset.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use indexmap::IndexMap;

use crate::assets::asset_tables::{self, OpenTables, TableRef};
use crate::assets::manifest::validate;
use crate::assets::{AssetFiles, AssetReport, manifest};
use crate::compilers::assets::includes::TEXT_TABLE_SCHEMA;
use crate::compilers::font_compiler::CompiledFont;
use crate::compilers::manifest_paths::resolved;
use crate::compilers::text_encoder::{CodePage, default_page};
use crate::documents::{Document, DocumentRef, Images, Owner};
use crate::engine;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::GameRef;
use crate::texts::code_pages::{self, Glyphs};
use crate::texts::context::TextContext;
use crate::texts::{fonts, tables};

/// The schema of a proportional font.
const FONT_SCHEMA: &str = "capsule.font/2";

/// Milliseconds after a change until every asset is compiled again.
const CHECK_DELAY: u64 = 250;

/// What the build says about a manifest.
#[derive(Clone, Debug, Default)]
pub struct Verdict {
   /// What is wrong with its keys.
   pub problems: Vec<String>,
   /// What is wrong with each asset; nothing when it compiles.
   pub assets: IndexMap<String, Option<String>>,
}

impl Verdict {
   /// How many assets there are and how many have problems, for people.
   pub fn summary(&self) -> String {
      let failed = self.assets.values().flatten().count();
      let state = match self.problems.len() + failed {
         0 => "all compile".to_string(),
         bad => format!("{bad} with problems"),
      };
      format!("{} assets · {state}", self.assets.len())
   }

   /// What is wrong with an asset.
   pub fn problem_of(&self, key: &str) -> Option<&str> {
      self.assets.get(key)?.as_deref()
   }
}

/// The fixed-width font of a game: its code page and its glyphs by code.
type ScreenGlyphs = (Rc<CodePage>, Rc<Glyphs>);

/// A compile of every asset that waits or runs beside the window.
#[derive(Default)]
enum Check {
   /// None is needed.
   #[default]
   Done,
   /// Starts a while after the last change: at a time, once the clock was read.
   Waits(Option<u64>),
   /// Runs.
   Runs(Receiver<Verdict>),
}

/// The open asset manifest and what its tabs share.
pub struct AssetSession {
   /// The game.
   pub game: GameRef,
   /// The manifest.
   pub document: DocumentRef,
   owner: Rc<Owner>,
   context: RefCell<Rc<TextContext>>,
   /// The game's fixed-width font with the page that names its glyphs; read when a text is first drawn.
   screen_font: RefCell<Option<ScreenGlyphs>>,
   /// Why the game's placeholders or code page cannot be used.
   problem: RefCell<Option<String>>,
   tables: RefCell<OpenTables>,
   fonts: RefCell<IndexMap<PathBuf, DocumentRef>>,
   verdict: RefCell<Rc<Verdict>>,
   check: RefCell<Check>,
   /// The manifest's revision the last check was asked for.
   checked: Cell<u64>,
   changes: Cell<u64>,
   /// Verdicts there were.
   verdicts: Cell<u64>,
}

impl AssetSession {
   /// A session for a manifest of a game.
   pub fn new(game: &GameRef, document: DocumentRef, owner: Rc<Owner>) -> Rc<Self> {
      let (context, problem) = Self::read_context(document.path());
      let session = Rc::new(Self {
         game: Rc::clone(game),
         document,
         owner,
         context: RefCell::new(Rc::new(context)),
         screen_font: RefCell::default(),
         problem: RefCell::new(problem),
         tables: RefCell::default(),
         fonts: RefCell::default(),
         verdict: RefCell::default(),
         check: RefCell::default(),
         checked: Cell::new(u64::MAX),
         changes: Cell::new(0),
         verdicts: Cell::new(0),
      });
      session.start_check();
      session
   }

   fn read_context(path: &Path) -> (TextContext, Option<String>) {
      match TextContext::for_file(path, None, None) {
         Ok(context) => (context, None),
         Err(problem) => {
            let plain = TextContext::plain().expect("the engine's own code page can be read");
            (plain, Some(problem.message().to_string()))
         }
      }
   }

   /// Reads the game's code page and placeholders again: another page may have changed them.
   pub fn follow_files(&self) {
      let (mut context, problem) = Self::read_context(self.document.path());
      context.open_fonts.clone_from(&self.context.borrow().open_fonts);
      self.context.replace(Rc::new(context));
      self.problem.replace(problem);
      self.screen_font.replace(None);
      self.checked.set(u64::MAX);
      self.touch();
   }

   /// Something shown changed.
   pub fn touch(&self) {
      self.changes.set(self.changes.get() + 1);
   }

   /// Grows with every change of the manifest, its tables, its fonts and what the build says.
   pub fn revision(&self) -> u64 {
      self.verdicts.get() + self.data_revision()
   }

   /// Grows with every change of the manifest, its tables, its fonts and the files its texts are drawn with.
   pub fn data_revision(&self) -> u64 {
      let of = |documents: &IndexMap<PathBuf, DocumentRef>| -> u64 {
         documents.values().map(|document| document.revision()).sum()
      };
      self.changes.get() + self.document.revision() + of(&self.tables.borrow()) + of(&self.fonts.borrow())
   }

   // -- texts --------------------------------------------------------------------------------------------------------

   /// The code page, placeholders and fonts texts are drawn with.
   pub fn context(&self) -> Rc<TextContext> {
      Rc::clone(&self.context.borrow())
   }

   /// The game's code page.
   pub fn page(&self) -> Rc<CodePage> {
      Rc::clone(&self.context.borrow().page)
   }

   /// The game's fixed-width font; the engine's when the game's cannot be read.
   pub fn screen_font(&self) -> Outcome<ScreenGlyphs> {
      if let Some(known) = &*self.screen_font.borrow() {
         return Ok(known.clone());
      }

      let own = code_pages::font_for(self.document.path());
      let (page, glyphs) = own.or_else(|_| Self::plain_font())?;
      let found = (page, Rc::new(glyphs));
      self.screen_font.replace(Some(found.clone()));
      Ok(found)
   }

   /// The engine's own fixed-width font.
   pub fn plain_font() -> Outcome<(Rc<CodePage>, Glyphs)> {
      let page = default_page()?;
      let glyphs = code_pages::glyphs_of(&[engine::default_font()?], &page)?;
      Ok((page, glyphs))
   }

   /// Why the game's placeholders or code page cannot be used.
   pub fn context_problem(&self) -> Option<String> {
      self.problem.borrow().clone()
   }

   /// The tables the manifest and its includes list, and their translations beside them.
   pub fn table_refs(&self) -> Vec<TableRef> {
      asset_tables::table_set(&self.document.data(), self.document.path())
   }

   /// The fonts the manifest and its includes have: the key and the file.
   pub fn font_refs(&self) -> Vec<(String, PathBuf)> {
      asset_tables::fonts(&self.document.data(), self.document.path())
   }

   /// A text table to edit.
   pub fn table(&self, path: &Path) -> Outcome<DocumentRef> {
      let path = resolved(path);

      if let Some(open) = self.tables.borrow().get(&path) {
         return Ok(Rc::clone(open));
      }

      let workspace = self.game.workspace();
      let table = workspace.open_with(&path, TEXT_TABLE_SCHEMA, &self.owner, tables::open)?;
      self.touch();
      self.tables.borrow_mut().insert(path, Rc::clone(&table));
      Ok(table)
   }

   /// A font to edit; texts are drawn with it as it is now.
   pub fn font(&self, path: &Path) -> Outcome<DocumentRef> {
      let path = resolved(path);

      if let Some(open) = self.fonts.borrow().get(&path) {
         return Ok(Rc::clone(open));
      }

      let workspace = self.game.workspace();
      let font = workspace.open_with(&path, FONT_SCHEMA, &self.owner, fonts::open)?;
      self.touch();
      self.fonts.borrow_mut().insert(path.clone(), Rc::clone(&font));
      let mut context = (**self.context.borrow()).clone();
      context.open_fonts.insert(path, Rc::clone(&font));
      self.context.replace(Rc::new(context));
      Ok(font)
   }

   /// A font of the manifest compiled as it is now; nothing when no font has the key.
   pub fn compiled_font(&self, key: &str) -> Outcome<Option<Rc<CompiledFont>>> {
      let fonts = self.font_refs();
      // The last font of a key counts, as in the build.
      let file = fonts.iter().rev().find(|(known, _)| known == key);
      file.map(|(_, path)| self.context().font(path)).transpose()
   }

   /// A text of the manifest's tables; tables that `is_first` names are looked at first.
   pub fn table_text(&self, key: &str, is_first: impl Fn(&TableRef) -> bool) -> Option<String> {
      let mut tables = self.table_refs();
      tables.sort_by_key(|table| !is_first(table));
      tables.iter().find_map(|table| {
         let table = self.table(&table.path).ok()?;
         let row = tables::entry(&table.data(), key).ok()?;
         Some(row.text)
      })
   }

   /// Every text table that is open.
   pub fn open_tables(&self) -> OpenTables {
      self.tables.borrow().clone()
   }

   /// Another document of the page: a screen plan, for example.
   pub fn open_other(
      &self,
      path: &Path,
      schema: &str,
      opener: impl FnOnce(&Path) -> Outcome<DocumentRef>,
   ) -> Outcome<DocumentRef> {
      self.game.workspace().open_with(path, schema, &self.owner, opener)
   }

   /// Shares a document the page made for a file, instead of what it had open for that file.
   pub fn share(&self, document: DocumentRef) -> DocumentRef {
      let workspace = self.game.workspace();
      workspace.forget(document.path(), &self.owner);
      workspace.adopt(document, &self.owner)
   }

   /// Whether something of the page is not saved.
   pub fn is_dirty(&self) -> bool {
      let held = self.game.workspace().held_by(&self.owner);
      self.document.is_dirty() || held.iter().any(|document| document.is_dirty())
   }

   /// Writes every changed file of the page.
   pub fn save(&self) -> Outcome<()> {
      if self.document.is_dirty() || !self.document.path().exists() {
         self.document.save()?;
      }

      self.save_others()
   }

   /// Writes the changed tables, fonts and plans, not the manifest.
   pub fn save_others(&self) -> Outcome<()> {
      let held = self.game.workspace().held_by(&self.owner);
      held
         .iter()
         .filter(|document| document.is_dirty() && !Rc::ptr_eq(document, &self.document))
         .try_for_each(|document| document.save())
   }

   // -- the build's checks -------------------------------------------------------------------------------------------

   /// Compiles an asset as it is now.
   pub fn compile(&self, asset: &Json) -> AssetReport {
      let data = self.document.data();
      manifest::compile(&data, asset, &AssetFiles::of(&self.document), &self.page())
   }

   /// What the last check of every asset said.
   pub fn verdict(&self) -> Rc<Verdict> {
      Rc::clone(&self.verdict.borrow())
   }

   fn start_check(&self) {
      self.checked.set(self.document.revision());
      let data = self.document.data().clone();
      let folder = self.document.folder().to_path_buf();
      let pending = self.document.images().imported();
      let page = (*self.page()).clone();
      let (sender, receiver) = channel();
      std::thread::spawn(move || {
         let images = Images::default();
         pending
            .into_iter()
            .for_each(|(path, image)| images.add(&path, image));
         let files = AssetFiles {
            folder: &folder,
            images: &images,
         };
         let (problems, reports) = validate(&data, &files, &page);
         let assets = reports.into_iter().map(|(key, report)| (key, report.error));

         // Nobody listens any more once another manifest is open.
         let _ = sender.send(Verdict {
            problems,
            assets: assets.collect(),
         });
      });
      self.check.replace(Check::Runs(receiver));
   }

   /// Whether a check waits or runs, or is needed.
   pub fn is_checking(&self) -> bool {
      self.checked.get() != self.document.revision() || !matches!(*self.check.borrow(), Check::Done)
   }

   /// Goes on with the check of every asset. Tells whether there is a new verdict.
   pub fn tick(&self, now: u64) -> bool {
      if self.checked.get() != self.document.revision() {
         self.checked.set(self.document.revision());
         self.check.replace(Check::Waits(None));
      }

      let received = match &mut *self.check.borrow_mut() {
         Check::Done => return false,
         Check::Waits(since) => {
            let since = *since.get_or_insert(now);

            if now.saturating_sub(since) < CHECK_DELAY {
               return false;
            }

            None
         }
         Check::Runs(receiver) => match receiver.try_recv() {
            Ok(verdict) => Some(Some(verdict)),
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Some(None),
         },
      };

      match received {
         None => {
            self.start_check();
            false
         }
         Some(verdict) => {
            self.check.replace(Check::Done);
            self.verdict.replace(Rc::new(verdict.unwrap_or_default()));
            self.verdicts.set(self.verdicts.get() + 1);
            true
         }
      }
   }

   /// Compiles every asset at once.
   pub fn validate(&self) -> Rc<Verdict> {
      let files = AssetFiles::of(&self.document);
      let (problems, reports) = validate(&self.document.data(), &files, &self.page());
      let assets = reports.into_iter().map(|(key, report)| (key, report.error));
      self.verdict.replace(Rc::new(Verdict {
         problems,
         assets: assets.collect(),
      }));
      self.checked.set(self.document.revision());
      self.check.replace(Check::Done);
      self.verdicts.set(self.verdicts.get() + 1);
      self.verdict()
   }

   /// The manifest's files.
   pub fn files(&self) -> AssetFiles<'_> {
      AssetFiles::of(&self.document)
   }

   /// The manifest.
   pub fn manifest(&self) -> &Document {
      &self.document
   }
}
