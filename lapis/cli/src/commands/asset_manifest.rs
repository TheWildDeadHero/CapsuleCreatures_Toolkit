//! `capsule-studio manifest ...`: the files an asset manifest includes, and its languages.

use studio_core::assets::asset_tables::{self, OpenTables, TableRef};
use studio_core::documents::DocumentRef;
use studio_core::json::Json;
use studio_core::texts::tables;
use studio_core::{Outcome, refuse};

use super::common::{edit_and_save, unless_left_out, write_text};
use super::text_box::open;
use super::text_table::{PRINTED, context, context_arguments};
use crate::parser::{Arguments, Parser};

/// Missing keys a message names.
const KEYS_SHOWN: usize = 5;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("manifest", "an asset manifest's includes and text tables");
   group.commands_named("ACTION");

   for (word, key) in [("includes", "includes"), ("tables", "text_tables")] {
      let command = group.command(word, format!("list, add or remove the manifest's {key}"));
      command.argument("manifest");
      command
         .argument("action")
         .optional()
         .choices(["add", "remove", "up", "down"]);
      command.argument("path").optional();
      command.run(move |given| files(given, key));
   }

   let command = group.command(
      "check",
      "the engine's check of the whole manifest (includes, tables, fonts) and its fit",
   );
   command.argument("manifest");
   command
      .argument("--fit-report")
      .help("write the fit report (JSON) here");
   context_arguments(command);
   command
      .argument("--language")
      .help("the build's language (the asset compiler's --language)");
   command.run(check);

   let command = group.command(
      "translations",
      "the keys a language's tables lack that another language has (other languages: the manifest's own, and \
       tables of the same name in sibling folders)",
   );
   command.argument("manifest");
   command.run(translations);

   let command = group.command(
      "languages",
      "the languages of the manifest's tables, the build language and fallback, the engine's verdict and each \
       language's missing keys",
   );
   command.argument("manifest");
   command
      .argument("--language")
      .help("check a build in this language (the asset compiler's --language)");
   command.run(languages);

   for (word, key) in [("language", "language"), ("fallback", "fallback_language")] {
      let command = group.command(word, format!("set the manifest's {key} (- leaves it out)"));
      command.argument("manifest");
      command.argument("value");
      command.run(move |given| language(given, key));
   }
}

fn files(given: &Arguments, list: &str) -> Outcome<u8> {
   let document = open(given)?;

   if let Some(action) = given.maybe("action") {
      let Some(path) = given.maybe("path").filter(|path| !path.is_empty()) else {
         refuse!("{action} needs a path");
      };

      match action {
         "add" => {
            edit_and_save(&document, "Add", |data| {
               asset_tables::add_entry(data, document.path(), list, path)
            })?;
         }
         "remove" => edit_and_save(&document, "Remove", |data| {
            asset_tables::remove_entry(data, list, path)
         })?,
         _ => {
            let distance = if action == "up" { -1 } else { 1 };
            edit_and_save(&document, "Move", |data| {
               asset_tables::move_entry(data, list, path, distance)
            })?;
         }
      }
   }

   for path in asset_tables::entries(&document.data(), list) {
      println!("  {path}");
   }

   Ok(0)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let context = context(given.text("manifest"), given)?;
   let report = asset_tables::fit_report(
      &document.data(),
      document.folder(),
      &context.page,
      context.field.as_deref(),
      given.maybe("language"),
   );
   let (fit, assets) = match report {
      Ok(report) => report,
      Err(problem) => {
         println!("error: {problem}");
         return Ok(1);
      }
   };
   let name = document.path().file_name().unwrap_or_default().to_string_lossy();
   println!(
      "{name}: {assets} assets; {} authored texts checked against their box: {} lines wider ({} lines with \
       placeholders measured without them)",
      fit.checked, fit.over, fit.with_placeholders
   );

   if let Some(path) = given.maybe("fit_report").filter(|path| !path.is_empty()) {
      write_text(path, &format!("{}\n", PRINTED.format(&fit.to_json())))?;
   }

   Ok(u8::from(fit.over > 0))
}

fn open_tables(tables: Vec<TableRef>) -> Outcome<OpenTables> {
   let opened = tables.into_iter().map(|table| {
      let document: DocumentRef = tables::open(&table.path)?;
      Ok((table.path, document))
   });
   opened.collect()
}

fn joined_or(names: &[String], missing: &str) -> String {
   if names.is_empty() {
      missing.to_string()
   } else {
      names.join(", ")
   }
}

fn some_keys(keys: &[String]) -> String {
   keys[..keys.len().min(KEYS_SHOWN)].join(", ")
}

fn translations(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let tables = open_tables(asset_tables::table_set(&document.data(), document.path()))?;
   let mut languages: Vec<String> = tables
      .values()
      .map(|table| {
         let data = table.data();
         let language = data.get("language").unwrap_or(&Json::Null);
         let language = data.has("language").then(|| studio_core::json::plain(language));
         language.unwrap_or_default()
      })
      .collect();
   languages.sort_unstable();
   languages.dedup();

   for language in languages.iter_mut().filter(|language| language.is_empty()) {
      *language = "(every)".to_string();
   }

   println!(
      "{} tables, languages: {}",
      tables.len(),
      joined_or(&languages, "none")
   );
   let missing = asset_tables::missing_translations(&tables);

   for (language, keys) in &missing {
      println!(
         "  {language}: {} keys missing, e.g. {}",
         keys.len(),
         some_keys(keys)
      );
   }

   Ok(u8::from(!missing.is_empty()))
}

fn languages(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let data = document.data();
   let file = document.path();
   let tables = open_tables(asset_tables::tables(&data, file))?;
   let asked = given.maybe("language");
   let known = asset_tables::languages(&data, file, &tables);
   let build = asset_tables::build_language(&data, file, asked, &tables);
   let fallback = asset_tables::language_setting(&data, "fallback_language")?;
   println!(
      "{} tables listed, languages: {}",
      tables.len(),
      joined_or(&known, "none")
   );
   println!(
      "  manifest language {}, fallback {}; a build takes {}",
      asset_tables::language_setting(&data, "language")?.unwrap_or("-"),
      fallback.unwrap_or("-"),
      build
         .as_deref()
         .filter(|build| !build.is_empty())
         .unwrap_or("no language")
   );
   let problem = asset_tables::language_problem(&data, file, asked, &tables);

   if let Some(problem) = &problem {
      println!("  error: {problem}");
   }

   for (language, keys) in asset_tables::missing_translations(&tables) {
      let filled = asset_tables::fallback_keys(&tables, &language, fallback);
      let note = match fallback {
         Some(fallback) if !filled.is_empty() => {
            format!(", {} from the fallback {fallback}", filled.len())
         }
         _ => String::new(),
      };
      println!(
         "  {language}: {} keys missing{note}, e.g. {}",
         keys.len(),
         some_keys(&keys)
      );
   }

   Ok(u8::from(problem.is_some()))
}

fn language(given: &Arguments, key: &str) -> Outcome<u8> {
   let document = open(given)?;
   edit_and_save(&document, "Language", |data| {
      asset_tables::set_language(
         data,
         document.path(),
         key,
         unless_left_out(given.text("value")),
         &OpenTables::new(),
      )
   })?;
   println!(
      "{key}: {}",
      asset_tables::language_setting(&document.data(), key)?.unwrap_or("-")
   );
   Ok(0)
}
