//! Every text of a game with where it is, and the characters its code page lacks.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use super::code_pages::{game_folder, unmapped, without_markup};
use crate::compilers::battle::manifest::view_of;
use crate::compilers::battle::presenters::PRESENTER_TEXTS;
use crate::compilers::battle::texts::{PLURAL_KEY, PLURAL_RULES, compile_terms, plural_of};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::script::language::Language;
use crate::compilers::script::lexer::{TokenKind, tokenize};
use crate::compilers::text_encoder::{CodePage, TERM_FORMS};
use crate::documents::Document;
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr_text};
use crate::python_text::plain_line_ends;
use crate::refuse;
use crate::studio::GAME_FILES;

/// The schema of battle data.
const BATTLE_SCHEMA: &str = "capsule.battle/1";

/// The lists of battle data whose entries have names, with the word for one entry.
const BATTLE_LISTS: [(&str, &str); 12] = [
   ("types", "type"),
   ("categories", "category"),
   ("moves", "move"),
   ("species", "species"),
   ("parties", "party"),
   ("presenters", "presenter"),
   ("passives", "passive"),
   ("items", "item"),
   ("statuses", "status"),
   ("weathers", "weather"),
   ("traits", "trait"),
   ("formats", "format"),
];

/// The list whose entries say something themselves.
const PRESENTERS: &str = "presenters";

/// The lists whose entries hold texts by name.
const LISTS_WITH_TEXTS: [&str; 2] = ["statuses", "weathers"];

/// The conditions a game makes, with the word for one.
const CONDITION_LISTS: [(&str, &str); 3] = [
   ("volatiles", "volatile"),
   ("side_conditions", "side condition"),
   ("field_conditions", "field condition"),
];

/// A text of a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameText {
   /// Where it is, for people.
   pub place: String,
   /// The text.
   pub text: String,
   /// Whether it may hold markup, such as "{user}".
   pub has_markup: bool,
}

impl GameText {
   fn new(place: String, text: &str, has_markup: bool) -> Self {
      Self {
         place,
         text: text.to_string(),
         has_markup,
      }
   }
}

/// A value for people; what is missing reads "None".
fn shown(entry: &Json, key: &str) -> String {
   plain(entry.get(key).unwrap_or(&Json::Null))
}

/// The entries of a list that are objects.
fn records<'a>(data: &'a Json, key: &str) -> impl Iterator<Item = &'a Json> {
   data
      .entries(key)
      .iter()
      .filter(|entry| entry.as_object().is_some())
}

/// The texts of an object, by name.
fn named_texts<'a>(entry: &'a Json, key: &str) -> impl Iterator<Item = (&'a String, &'a str)> {
   let texts = entry.get(key).and_then(Json::as_object);
   let texts = texts.into_iter().flatten();
   texts.filter_map(|(name, text)| Some((name, text.as_text()?)))
}

fn asset_texts(path: &Path) -> Vec<GameText> {
   let data = json::load(path).unwrap_or_default();
   let texts = data
      .entries("assets")
      .iter()
      .filter(|asset| asset.text("kind") == Some("text"));
   texts
      .filter_map(|asset| {
         let place = format!("assets: {}", shown(asset, "key"));
         Some(GameText::new(place, asset.text("text")?, false))
      })
      .collect()
}

/// The words of a battle for its concepts, each with its form; a word the battle's build refuses is left at the
/// engine's.
fn terms(data: &Json) -> Outcome<Vec<(String, String, String)>> {
   let mut terms = compile_terms(&Json::object([]), "terms")?;
   let given = data.get("terms");
   let rule = given
      .and_then(|given| given.text(PLURAL_KEY))
      .filter(|rule| !rule.is_empty())
      .unwrap_or(PLURAL_RULES[0]);
   let [one_form, many_form] = TERM_FORMS;

   for (concept, word) in given.and_then(Json::as_object).into_iter().flatten() {
      let Some(one) = word.as_text().or_else(|| word.text(one_form)) else {
         continue;
      };
      let many = match word.get(many_form) {
         Some(many) => many.as_text().map(str::to_string),
         None => Some(plural_of(one, rule)),
      };

      if let Some(many) = many
         && terms.has(concept)
      {
         terms.set(
            concept,
            Json::object([(one_form, one.into()), (many_form, many.into())]),
         );
      }
   }

   let words = terms
      .as_object()
      .into_iter()
      .flatten()
      .flat_map(|(concept, forms)| {
         let forms = forms.as_object().into_iter().flatten();
         forms.map(|(form, word)| (concept.clone(), form.clone(), plain(word)))
      });
   Ok(words.collect())
}

fn battle_texts(path: &Path) -> Outcome<Vec<GameText>> {
   let data = view_of(path).or_else(|_| json::load(path)).unwrap_or_default();
   let mut found = Vec::new();

   if data.as_object().is_none() {
      return Ok(found);
   }

   for (list, word) in BATTLE_LISTS {
      for entry in records(&data, list) {
         let place = format!("battle: {word} {}", shown(entry, "name"));

         if let Some(name) = entry.text("name") {
            found.push(GameText::new(place.clone(), name, false));
         }

         if list == PRESENTERS {
            let texts = PRESENTER_TEXTS
               .into_iter()
               .filter_map(|key| Some((key, entry.text(key)?)));
            found.extend(texts.map(|(key, text)| GameText::new(format!("{place} {key}"), text, true)));
         }

         if LISTS_WITH_TEXTS.contains(&list) {
            let texts = named_texts(entry, "texts");
            found.extend(texts.map(|(key, text)| GameText::new(format!("{place} {key}"), text, true)));
         }
      }
   }

   for (list, word) in CONDITION_LISTS {
      for entry in records(&data, list) {
         let Some(name) = entry.text("name") else {
            continue;
         };
         let place = format!("battle: {word} {name}");
         found.push(GameText::new(place.clone(), name, false));
         let texts = named_texts(entry, "texts");
         found.extend(texts.map(|(key, text)| GameText::new(format!("{place} {key}"), text, true)));
      }
   }

   let messages = named_texts(&data, "messages");
   found.extend(messages.map(|(key, text)| GameText::new(format!("battle: message {key}"), text, true)));
   found.extend(label_texts(&data));

   if data.text("schema") == Some(BATTLE_SCHEMA) {
      for (concept, form, word) in terms(&data)? {
         found.push(GameText::new(
            format!("battle: term {concept} ({form})"),
            &word,
            false,
         ));
      }
   }

   Ok(found)
}

/// The labels of a battle's stats, stages and resources.
fn label_texts(data: &Json) -> Vec<GameText> {
   let mut found = Vec::new();

   for stat in records(data, "stats") {
      if let Some(label) = stat.text("label") {
         let place = format!("battle: stat {} label", shown(stat, "name"));
         found.push(GameText::new(place, label, false));
      }
   }

   for stage in records(data, "stages") {
      let name = stage
         .get("name")
         .or_else(|| stage.get("stat"))
         .unwrap_or(&Json::Null);

      if let Some(label) = stage.text("label") {
         let place = format!("battle: stage {} label", plain(name));
         found.push(GameText::new(place, label, false));
      } else if let (false, Some(name)) = (stage.has("stat"), name.as_text()) {
         found.push(GameText::new(format!("battle: stage {name} name"), name, false));
      }
   }

   for resource in records(data, "resources") {
      let label = resource.get("label").or_else(|| resource.get("name"));

      if let (Some(name), Some(label)) = (resource.text("name"), label.and_then(Json::as_text)) {
         found.push(GameText::new(
            format!("battle: resource {name} label"),
            label,
            false,
         ));
      }
   }

   found
}

fn location_texts(path: &Path) -> Vec<GameText> {
   let data = json::load(path).unwrap_or_default();
   let locations = data.get("locations").and_then(Json::as_object);
   let named = locations.into_iter().flatten();
   named
      .filter_map(|(key, location)| {
         let place = format!("world: location {key}");
         Some(GameText::new(place, location.text("name")?, false))
      })
      .collect()
}

fn script_texts(path: &Path) -> Outcome<Vec<GameText>> {
   let data = json::load(path).unwrap_or_default();
   let language = Language::current()?;
   let mut found = Vec::new();

   for source in data.entries("sources").iter().map(plain) {
      let file = path.with_file_name("").join(&source);
      let Ok(text) = std::fs::read_to_string(&file) else {
         continue;
      };
      let name: Rc<str> = file.file_name().unwrap_or_default().to_string_lossy().into();
      let tokens = tokenize(&plain_line_ends(&text), &name, &language).unwrap_or_default();
      let texts = tokens.iter().filter(|token| token.kind == TokenKind::Text);
      found.extend(texts.map(|token| {
         let place = format!("scripts: {source} line {}", token.line);
         GameText::new(place, &token.text, false)
      }));
   }

   Ok(found)
}

/// The files a project names, with their keys; they may be missing.
fn game_files(project: &Document) -> Outcome<Vec<(&'static str, PathBuf)>> {
   let folder = game_folder(project.path());
   let data = project.data();
   let mut files = Vec::new();

   for (key, _) in GAME_FILES {
      let Some(file) = data.given(key) else {
         continue;
      };
      let Some(file) = file.as_text().filter(|file| !file.is_empty()) else {
         let name = project.path().file_name().unwrap_or_default();
         refuse!(
            "{}: {} must be a path relative to the game folder",
            name.to_string_lossy(),
            repr_text(key)
         );
      };
      files.push((key, resolved(&folder.join(file))));
   }

   Ok(files)
}

/// Every text of a game that its code page must hold.
pub fn texts(project: &Document) -> Outcome<Vec<GameText>> {
   let mut found = Vec::new();

   for (key, path) in game_files(project)? {
      if path.is_file() {
         found.extend(match key {
            "assets" => asset_texts(&path),
            "battle" => battle_texts(&path)?,
            "maps" => location_texts(&path),
            "scripts" => script_texts(&path)?,
            _ => Vec::new(),
         });
      }
   }

   Ok(found)
}

/// The characters of a game's texts its code page lacks, each with the places it is used.
pub fn missing(project: &Document, page: &CodePage) -> Outcome<IndexMap<String, Vec<String>>> {
   let mut missing: IndexMap<String, Vec<String>> = IndexMap::new();

   for used in texts(project)? {
      let text = if used.has_markup {
         without_markup(&used.text)
      } else {
         used.text
      };

      for character in unmapped(page, &text) {
         missing.entry(character).or_default().push(used.place.clone());
      }
   }

   Ok(missing)
}
