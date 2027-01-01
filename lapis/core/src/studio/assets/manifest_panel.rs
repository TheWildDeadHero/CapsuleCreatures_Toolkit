//! The Manifest tab: the files the manifest is made of, the language a build takes, and the check of everything
//! together.

use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, choice_of, state};
use super::session::AssetSession;
use crate::assets::asset_tables::{self, LANGUAGE_KEYS};
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind};

/// The lists of files: the manifest's key, what it is called, and the label of adding to it.
const LISTS: [(&str, &str, &str); 2] = [
   ("includes", "Includes (asset manifests)", "Add include"),
   ("text_tables", "Text tables", "Add text table"),
];

/// What the choice of no language says.
const NOT_SET: &str = "(not set)";

/// The settings that choose a language: what they are called, the label of a change, and help.
const LANGUAGE_ROWS: [(&str, &str, &str); 2] = [
   (
      "Build language",
      "Build language",
      "The language a build takes (the asset compiler's --language wins); a key it lacks takes the fallback's text",
   ),
   (
      "Fallback language",
      "Fallback language",
      "A key the build language lacks takes this language's text",
   ),
];

/// Missing keys that are named.
const MISSING_SHOWN: usize = 5;

/// What stands before the first check.
const BEFORE_CHECK: &str = "Check runs the engine's asset compiler over the whole manifest.";

/// Width of a list to start with, in pixels.
const PANE_WIDTH: i32 = 340;

/// The Manifest tab.
pub struct ManifestPanel {
   desk: Desk,
   /// The file chosen in each of [`LISTS`].
   chosen: [String; 2],
   /// Which tables the manifest reaches.
   reached: String,
   languages: Vec<String>,
   /// What a build takes, or what is wrong with the languages.
   language_state: Outcome<String>,
   /// What the last check said.
   result: Outcome<String>,
}

/// The part of an element's name after its list's.
fn list_of(id: &str) -> Option<(usize, &str)> {
   let (list, part) = id.split_once('.')?;
   Some((LISTS.iter().position(|(key, _, _)| *key == list)?, part))
}

impl ManifestPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         chosen: Default::default(),
         reached: String::new(),
         languages: Vec::new(),
         language_state: Ok(String::new()),
         result: Ok(BEFORE_CHECK.to_string()),
      }
   }

   /// Tells which tables are reached and which translations miss keys.
   fn read_tables(&self) -> String {
      let session = &self.desk.session;
      let tables = session.table_refs();
      let mut languages: Vec<(&str, usize)> = Vec::new();

      for table in &tables {
         match languages
            .iter_mut()
            .find(|(language, _)| *language == table.language)
         {
            Some((_, count)) => *count += 1,
            None => languages.push((&table.language, 1)),
         }
      }

      let listed = tables.iter().filter(|table| table.is_listed).count();
      let counts: Vec<String> = languages
         .iter()
         .map(|(language, count)| format!("{count} {}", if language.is_empty() { "?" } else { language }))
         .collect();
      let mut text = format!(
         "{listed} tables listed, {} translations beside them: {}",
         tables.len() - listed,
         if counts.is_empty() {
            "none".to_string()
         } else {
            counts.join(", ")
         }
      );

      if languages.len() > 1 {
         let missing = tables
            .iter()
            .map(|table| Ok((table.path.clone(), session.table(&table.path)?)))
            .collect::<Outcome<asset_tables::OpenTables>>()
            .and_then(|open| self.missing_text(&open));
         text += &missing.unwrap_or_else(|problem| format!("\n{problem}"));
      }

      text
   }

   fn missing_text(&self, open: &asset_tables::OpenTables) -> Outcome<String> {
      let data = self.desk.session.document.data();
      let fallback = asset_tables::language_setting(&data, LANGUAGE_KEYS[1])?;
      let missing: BTreeMap<String, Vec<String>> =
         asset_tables::missing_translations(open).into_iter().collect();
      let lines = asset_tables::missing_translations(open)
         .into_iter()
         .filter(|(language, _)| missing.contains_key(language))
         .map(|(language, keys)| {
            let filled = asset_tables::fallback_keys(open, &language, fallback);
            let note = match (filled.len(), fallback) {
               (0, _) | (_, None) => String::new(),
               (count, Some(fallback)) => format!(" ({count} from the fallback {fallback})"),
            };
            let shown = keys[..keys.len().min(MISSING_SHOWN)].join(", ");
            format!("\n{language} lacks {} keys{note}, e.g. {shown}", keys.len())
         });
      Ok(lines.collect())
   }

   fn read_languages(&mut self) {
      let session = Rc::clone(&self.desk.session);
      let (data, file, open) = (
         session.document.data(),
         session.document.path(),
         session.open_tables(),
      );
      self.languages = asset_tables::languages(&data, file, &open);
      self.language_state = match asset_tables::language_problem(&data, file, None, &open) {
         Some(problem) => Err(crate::StudioError::new(problem)),
         None => Ok(match asset_tables::build_language(&data, file, None, &open) {
            Some(language) if !language.is_empty() => format!("A build takes {language}."),
            _ => "The tables name no language.".to_string(),
         }),
      };
   }

   fn check(&mut self) {
      let session = &self.desk.session;
      let context = session.context();
      let fit = asset_tables::fit_report(
         &session.document.data(),
         session.document.folder(),
         &context.page,
         context.field.as_deref(),
         None,
      );
      self.result = fit.map(|(fit, assets)| {
         let fit = fit.to_json();
         let count = |key: &str| fit.integer(key).unwrap_or(0);
         format!(
            "Compiles: {assets} assets; {} authored texts checked against their box: {} lines wider ({} lines with \
             placeholders measured without them).",
            count("checked"),
            count("over"),
            count("with_placeholders")
         )
      });
   }

   fn list_pane(&self, at: usize) -> Element {
      let (key, heading, _) = LISTS[at];
      let data = self.desk.session.document.data();
      let rows = asset_tables::entries(&data, key)
         .into_iter()
         .map(|entry| Row::new(&entry, [&entry]))
         .collect();
      let id = |part: &str| format!("{key}.{part}");
      let button = |part: &str, label: &str| Element::button(id(part), label, "");
      Element::group(
         Kind::Column,
         id("pane"),
         vec![
            Element::heading(id("heading"), heading),
            Element::rows(id("list"), &self.chosen[at], rows).growing(),
            Element::group(
               Kind::Row,
               id("buttons"),
               vec![
                  button("add", "Add..."),
                  button("remove", "Remove"),
                  button("up", "Up"),
                  button("down", "Down"),
               ],
            ),
         ],
      )
      .wide(PANE_WIDTH)
   }

   fn language(&self, key: &str) -> Option<String> {
      let data = self.desk.session.document.data();
      asset_tables::language_setting(&data, key)
         .ok()
         .flatten()
         .map(str::to_string)
   }

   fn choose_language(&mut self, at: usize, input: &Input) {
      let key = LANGUAGE_KEYS[at];
      let value = input.text().filter(|text| *text != NOT_SET).map(str::to_string);

      if self.language(key) != value {
         let session = Rc::clone(&self.desk.session);
         let open = session.open_tables();
         self.desk.edit(LANGUAGE_ROWS[at].1, |data, _| {
            asset_tables::set_language(data, session.document.path(), key, value.as_deref(), &open)
         });
      }
   }

   fn change_list(&mut self, at: usize, part: &str, input: &Input) {
      let (key, _, _) = LISTS[at];
      let chosen = self.chosen[at].clone();
      let is_listed = asset_tables::entries(&self.desk.session.document.data(), key).contains(&chosen);

      match part {
         "list" => self.chosen[at] = input.text().unwrap_or_default().to_string(),
         "add" => {
            let folder = self.desk.session.document.folder().to_string_lossy().into_owned();
            let ask =
               Ask::path(&format!("{key}.add"), AskKind::OpenFile, "Add", &["*.json"]).starting(folder);
            self.desk.ask(ask);
         }
         "remove" if is_listed => {
            self.desk.edit("Remove", |data: &mut Json, _| {
               asset_tables::remove_entry(data, key, &chosen)
            });
         }
         "up" | "down" if is_listed => {
            let by = if part == "up" { -1 } else { 1 };
            self.desk.edit("Move", |data: &mut Json, _| {
               asset_tables::move_entry(data, key, &chosen, by)
            });
         }
         _ => {}
      }
   }
}

impl Panel for ManifestPanel {
   fn id(&self) -> &'static str {
      "manifest"
   }

   fn title(&self) -> &'static str {
      "Manifest"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.reached = self.read_tables();
      self.read_languages();
   }

   fn form(&self) -> Element {
      let mut side = vec![Element::heading("languages_heading", "Languages")];

      for (at, (label, _, tip)) in LANGUAGE_ROWS.iter().enumerate() {
         let value = self.language(LANGUAGE_KEYS[at]);
         let options = std::iter::once(NOT_SET.to_string()).chain(self.languages.iter().cloned());
         let choice = choice_of(
            LANGUAGE_KEYS[at],
            label,
            value.as_deref().unwrap_or(NOT_SET),
            options,
         );
         side.push(choice.with_tip(*tip).when(!self.languages.is_empty()));
      }

      side.push(match &self.language_state {
         Ok(text) => Element::text("language_state", text),
         Err(problem) => Element::problem("language_state", format!("error: {problem}")),
      });
      side.push(Element::text("reached", &self.reached));
      side.push(buttons(
         "check_buttons",
         [(
            "check",
            "Check",
            "Compile the whole manifest with the engine (tables, fonts, includes) and fit its authored texts",
         )],
      ));
      let problem = self
         .result
         .as_ref()
         .err()
         .map(|problem| format!("Does not compile: {problem}"));
      let result = self.result.as_deref().unwrap_or_default();
      side.push(state("result", problem.as_deref(), result));

      if let Some(problem) = self.desk.session.context_problem() {
         side.push(Element::problem("context_problem", problem));
      }

      Element::group(
         Kind::Split,
         "manifest_page",
         vec![
            self.list_pane(0),
            self.list_pane(1),
            Element::group(Kind::Scroll, "side_pane", side).growing(),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      if id == "check" {
         self.check();
      } else if let Some(at) = LANGUAGE_KEYS.iter().position(|key| *key == id) {
         self.choose_language(at, &input);
      } else if let Some((at, part)) = list_of(id) {
         self.change_list(at, part, &input);
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let (Some((at, "add")), Some(path)) = (list_of(id), answer.name("path")) else {
         return;
      };
      let (key, _, label) = LISTS[at];
      let session = Rc::clone(&self.desk.session);
      let file: &Path = session.document.path();
      let added = self
         .desk
         .edit(label, |data, _| asset_tables::add_entry(data, file, key, path));

      if let Some(entry) = added {
         self.chosen[at] = entry;
      }
   }
}
