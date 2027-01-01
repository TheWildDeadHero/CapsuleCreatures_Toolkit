//! What the texts of an asset manifest are encoded and measured with: the game's code page, its placeholders and the
//! compiled fonts.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::code_pages::{self, PAGE_SUFFIX};
use super::drawing::{PlaceholderCodes, stand_in};
use super::fonts;
use crate::compilers::field_placeholders::{BindingKind, FieldPlaceholders, encode_asset_text};
use crate::compilers::font_compiler::{CompiledFont, compile_font_file};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::script::battle_data::named_record_roles;
use crate::compilers::text_encoder::{CodePage, default_page};
use crate::documents::{ASSETS_SCHEMA, DocumentRef};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, plain};
use crate::studio::GAME_FILES;
use crate::worlds::game_file::find_project;

/// The usual name of a scripts manifest.
const SCRIPTS_FILE: &str = "scripts.json";

/// Folders a scripts manifest is looked for below another, at most.
const SCRIPTS_DEPTH: usize = 2;

/// Folders above a file its asset manifest is looked for in, its own included.
const OWNER_FOLDERS: usize = 3;

/// What texts are encoded and measured with.
#[derive(Clone)]
pub struct TextContext {
   /// The code page.
   pub page: Rc<CodePage>,
   /// The game's own placeholders, when its scripts declare them.
   pub field: Option<Rc<FieldPlaceholders>>,
   /// The scripts manifest they came from.
   pub scripts: Option<PathBuf>,
   /// The code page's file, when it is not the project's or the engine's.
   pub page_file: Option<PathBuf>,
   /// Fonts being edited: they count as they are now.
   pub open_fonts: HashMap<PathBuf, DocumentRef>,
   compiled: Rc<RefCell<HashMap<PathBuf, Rc<CompiledFont>>>>,
}

/// The files of a folder by name; none when it cannot be read.
fn files_in(folder: &Path) -> Vec<PathBuf> {
   let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
   let mut files: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
   files.sort_unstable();
   files
}

fn name_of(path: &Path) -> String {
   path
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned()
}

impl TextContext {
   /// The context of a manifest, a text table or a font. The scripts and the page are found unless they are given.
   pub fn for_file(path: &Path, scripts: Option<&Path>, page_file: Option<&Path>) -> Outcome<Self> {
      let page_file = page_file.map(Path::to_path_buf).or_else(|| find_code_page(path));
      let page = match &page_file {
         Some(file) => Rc::new(CodePage::load(file)?),
         None => code_pages::page_for(path)?,
      };
      let scripts = scripts.map(Path::to_path_buf).or_else(|| {
         let owner = owner_manifest(path);
         find_scripts(owner.as_deref().unwrap_or(path))
      });
      let field = scripts.as_deref().map(|file| load_placeholders(file, &page));
      Ok(Self {
         field: field.transpose()?.flatten().map(Rc::new),
         page,
         scripts,
         page_file,
         open_fonts: HashMap::new(),
         compiled: Rc::default(),
      })
   }

   /// The engine's own page, without placeholders.
   pub fn plain() -> Outcome<Self> {
      Ok(Self {
         page: default_page()?,
         field: None,
         scripts: None,
         page_file: None,
         open_fonts: HashMap::new(),
         compiled: Rc::default(),
      })
   }

   /// A font compiled for the page.
   pub fn font(&self, path: &Path) -> Outcome<Rc<CompiledFont>> {
      let path = resolved(path);

      if let Some(open) = self.open_fonts.get(&path) {
         return fonts::compile(open, &self.page).map(Rc::new);
      }

      if let Some(known) = self.compiled.borrow().get(&path) {
         return Ok(known.clone());
      }

      let font = Rc::new(compile_font_file(&path, &self.page)?);
      self.compiled.borrow_mut().insert(path, font.clone());
      Ok(font)
   }

   /// Encodes an asset's text, ending with the end code. The place begins the messages.
   pub fn encode(&self, text: &str, place: &str) -> Outcome<Vec<u8>> {
      encode_asset_text(Some(&text.into()), place, &self.page, self.field.as_deref())
   }

   /// What each of the game's placeholders shows in a preview.
   pub fn placeholder_codes(&self) -> Outcome<PlaceholderCodes> {
      let Some(field) = &self.field else {
         return Ok(PlaceholderCodes::new());
      };
      let shown = field.codes.iter().map(|(name, &argument)| {
         let term = field
            .bindings
            .get(name)
            .filter(|binding| binding.kind == BindingKind::Term);
         let codes = match term {
            Some(binding) => {
               let mut codes = field.term_codes(name, &binding.value, &binding.form())?;
               codes.pop();
               codes
            }
            None => stand_in(name, &self.page),
         };
         Ok((argument, codes))
      });
      shown.collect()
   }
}

/// The placeholders a scripts manifest declares; nothing when it declares none.
pub fn load_placeholders(path: &Path, page: &Rc<CodePage>) -> Outcome<Option<FieldPlaceholders>> {
   let name = name_of(path);
   let in_file = |problem: StudioError| StudioError::new(format!("{name}: manifest: {problem}"));
   let manifest = json::load(path).map_err(|problem| {
      in_file(StudioError::new(format!(
         "cannot read {}: {problem}",
         path.display()
      )))
   })?;

   if !manifest.has("placeholders") {
      return Ok(None);
   }

   let folder = path.parent().unwrap_or(Path::new(""));
   let records = named_record_roles(&manifest, folder).map_err(in_file)?;
   FieldPlaceholders::new(&manifest, page.clone(), records)
      .map(Some)
      .map_err(in_file)
}

/// The code page beside a manifest without a game, or one folder above it, when there is just one.
fn find_code_page(path: &Path) -> Option<PathBuf> {
   let path = resolved(path);

   if find_project(&path).is_some() {
      return None;
   }

   path.ancestors().skip(1).take(2).find_map(|folder| {
      let mut pages = files_in(folder);
      pages.retain(|page| name_of(page).ends_with(PAGE_SUFFIX));
      match pages.as_slice() {
         [page] => Some(page.clone()),
         _ => None,
      }
   })
}

/// The asset manifest that names a text table or a font; the path itself when it is one.
pub fn owner_manifest(path: &Path) -> Option<PathBuf> {
   let path = resolved(path);
   let folders = path.ancestors().skip(1).take(OWNER_FOLDERS);

   for candidate in folders.flat_map(files_in) {
      if !name_of(&candidate).ends_with(".json") {
         continue;
      }

      let text = std::fs::read_to_string(&candidate).unwrap_or_default();

      if !text.contains(ASSETS_SCHEMA) {
         continue;
      }

      let Ok(manifest) = json::parse(&text) else {
         continue;
      };

      if manifest.text("schema") != Some(ASSETS_SCHEMA) {
         continue;
      }

      let file = resolved(&candidate);
      let folder = candidate.parent().unwrap_or(Path::new(""));
      let names_it = |entry: &Json| resolved(&folder.join(plain(entry))) == path;
      let is_font = |asset: &Json| {
         asset.text("kind") == Some("font")
            && asset
               .get("font")
               .is_some_and(|font| font.is_true() && names_it(font))
      };

      if file == path
         || manifest.entries("text_tables").iter().any(names_it)
         || manifest.entries("assets").iter().any(is_font)
      {
         return Some(file);
      }
   }

   None
}

/// The scripts manifest of an asset manifest's game: the project's, or the one near it that names the assets.
pub fn find_scripts(manifest: &Path) -> Option<PathBuf> {
   let manifest = resolved(manifest);

   if let Some(project) = find_project(&manifest)
      && let Some(scripts) = project_scripts(&project)
      && scripts.is_file()
   {
      return Some(scripts);
   }

   let folders = manifest.ancestors().skip(1).take(2);
   folders
      .flat_map(|folder| (0..=SCRIPTS_DEPTH).flat_map(|depth| scripts_below(folder, depth)))
      .find(|candidate| names_assets(candidate, &manifest))
}

/// The scripts manifest a project names, when the paths it names are sound.
fn project_scripts(project: &Path) -> Option<PathBuf> {
   let document = code_pages::open_project(project).ok()?;
   let data = document.data();
   let is_path = |value: &Json| value.as_text().is_some_and(|path| !path.is_empty());

   if !GAME_FILES
      .iter()
      .all(|(key, _)| data.given(key).is_none_or(is_path))
   {
      return None;
   }

   Some(resolved(
      &code_pages::game_folder(document.path()).join(data.text("scripts")?),
   ))
}

fn scripts_below(folder: &Path, depth: usize) -> Vec<PathBuf> {
   if depth == 0 {
      let file = folder.join(SCRIPTS_FILE);
      return if file.exists() { vec![file] } else { Vec::new() };
   }

   let folders = files_in(folder).into_iter().filter(|entry| entry.is_dir());
   folders
      .flat_map(|inner| scripts_below(&inner, depth - 1))
      .collect()
}

fn names_assets(scripts: &Path, manifest: &Path) -> bool {
   let data = json::load(scripts).unwrap_or_default();
   let folder = scripts.parent().unwrap_or(Path::new(""));
   data
      .text("assets")
      .is_some_and(|assets| resolved(&folder.join(assets)) == manifest)
}
