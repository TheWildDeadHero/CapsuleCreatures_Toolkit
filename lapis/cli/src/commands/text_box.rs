//! `capsule-studio text-box ...`: text box styles and their menus.

use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use studio_core::assets::asset_tables;
use studio_core::assets::manifest::control_fonts;
use studio_core::compilers::font_compiler::CompiledFont;
use studio_core::documents::{ASSETS_SCHEMA, Document, DocumentRef};
use studio_core::json::{self, Json, format_flat, plain, repr_text};
use studio_core::python_text::{BY_PREFIX, stripped, whole_number};
use studio_core::texts::box_fields::{self, FieldGroup};
use studio_core::texts::box_preview::{self, BoxFonts};
use studio_core::texts::boxes::{self, ERROR_MARK, Place};
use studio_core::texts::context::TextContext;
use studio_core::texts::drawing::PlaceholderCodes;
use studio_core::texts::menu_run::{self, MenuRun};
use studio_core::texts::menus::{self, KINDS, MenuFieldKind, YES_NO_ITEMS};
use studio_core::texts::tables;
use studio_core::texts::window::{KeyPolicy, Run};
use studio_core::{Outcome, StudioError, refuse};

use super::common::{edit_and_save, unless_left_out, with_line_ends, write_picture};
use super::text::DEFAULT_SCALE;
use super::text_table::{PRINTED, context, context_arguments};
use crate::parser::{Arguments, Parser};

/// Beginning of an option that is a table's text.
const TEXT_PREFIX: &str = "text:";

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "text-box",
      "text box styles (asset kind text_box: window, frame, fonts)",
   );
   group.commands_named("ACTION");

   let command = group.command("list", "the styles");
   command.argument("manifest");
   command.run(list);

   let command = group.command("show", "a style's settings and checks");
   command.argument("manifest");
   command.argument("key");
   command.run(show);

   let command = group.command(
      "fields",
      "the settings the engine's text_box takes, with their ranges or words",
   );
   command.run(fields);

   let command = group.command("add", "add a style (text_box:NAME)");
   command.argument("manifest");
   command.argument("key");
   command.argument("--font").help("its font's asset key");
   command.argument("--like").help("copy another style");
   command.run(add);

   let command = group.command("remove", "remove a style");
   command.argument("manifest");
   command.argument("key");
   command.run(remove);

   let command = group.command(
      "set",
      "set window.KEY, frame.KEY (a number, a word, or - to leave it out), \
       preview.colors|frame_entries|frame_image, font or key",
   );
   command.argument("manifest");
   command.argument("key");
   command.argument("setting");
   command
      .argument("value")
      .help("a number, a word, text, a comma-separated list, or -");
   command.run(set);

   let command = group.command(
      "font",
      "the font a style's Font control N selects (- takes it out)",
   );
   command.argument("manifest");
   command.argument("key");
   command.argument("number").whole();
   command.argument("font");
   command.run(control_font);

   let command = group.command("preview", "draw the box with a text on a 240x160 screen to a PNG");
   command.argument("manifest");
   command.argument("key");
   command.argument("output");
   text_arguments(command);
   command
      .argument("--screen")
      .whole()
      .default(0)
      .help("which wait of the text (0: the first)");
   command
      .argument("--frame")
      .whole()
      .help("a frame of the typing instead of a wait");
   command.argument("--scale").whole().default(DEFAULT_SCALE);
   context_arguments(command);
   command.run(preview);

   let command = group.command(
      "timeline",
      "type a text in the style frame by frame and say when it waits and ends",
   );
   command.argument("manifest");
   command.argument("key");
   text_arguments(command);
   context_arguments(command);
   command.run(timeline);

   let command = group.command(
      "menu",
      "a style's menu (ui::MenuStyle): show, set NAME VALUE (- leaves it out), on, off",
   );
   command.argument("manifest");
   command.argument("key");
   command
      .argument("action")
      .optional()
      .default("show")
      .choices(["show", "set", "on", "off", "fields"]);
   command.argument("name").optional();
   command
      .argument("value")
      .optional()
      .help("a number, a word, comma-separated keys (cancel_keys), sprite:NAME, or -");
   command.run(menu);

   let command = group.command("menu-run", "run a style's menu over a key script frame by frame");
   command.argument("manifest");
   command.argument("key");
   menu_arguments(command);
   command.run(print_menu_run);

   let command = group.command("menu-preview", "draw a frame of a menu run to a PNG");
   command.argument("manifest");
   command.argument("key");
   command.argument("output");
   command
      .argument("--frame")
      .whole()
      .help("the frame (default: the last)");
   command.argument("--scale").whole().default(DEFAULT_SCALE);
   menu_arguments(command);
   command.run(menu_preview);

   let command = group.command(
      "migrate",
      "turn older studios' editor-data styles (editor.text_boxes) into text_box assets",
   );
   command.argument("manifest");
   command.run(migrate);

   let command = group.command("apply", "set a table's box to a style's width and lines");
   command.argument("manifest");
   command.argument("key");
   command.argument("table");
   command
      .argument("--font-name")
      .help("the table's name of the style's font (default: the table box's)");
   command.run(apply);
}

fn text_arguments(command: &mut Parser) {
   let source = command.group(false);
   command.argument("--text").within(source).help("a text (markup)");
   command
      .argument("--table")
      .within(source)
      .exactly(2)
      .metavar("TABLE KEY")
      .help("a table's text");
   command
      .argument("--keys")
      .default("advance")
      .choices(KeyPolicy::WORDS.map(|(word, _)| word))
      .help("none, advance (a press at each wait) or hold (Accept held)");
}

fn menu_arguments(command: &mut Parser) {
   command
      .argument("--items")
      .help("the options, | between them (text:KEY: a table's text); default the preview's");
   command
      .argument("--keys")
      .help("a key script (down, down*40, wait 10, a); default the preview's");
   command
      .argument("--kind")
      .choices(KINDS)
      .help("the kind of menu (default the preview's)");
   command.argument("--shown").whole().help("a list's rows shown");
   command.argument("--columns").whole().help("a grid's columns");
   context_arguments(command);
}

/// Opens the asset manifest a command names; it must exist.
pub fn open(given: &Arguments) -> Outcome<DocumentRef> {
   Document::open_named(Path::new(given.text("manifest")), ASSETS_SCHEMA)
}

/// A manifest with the key of the style a command names.
fn open_style(given: &Arguments) -> Outcome<(DocumentRef, String)> {
   let document = open(given)?;
   let key = boxes::full_key(given.text("key"))?;
   boxes::find(&document.data(), &key)?;
   Ok((document, key))
}

fn list(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let data = document.data();

   for style in boxes::styles(&data) {
      let shown = |name: &str| plain(&box_fields::value(style, FieldGroup::Window, name));
      let own = |name: &str| plain(style.get(name).unwrap_or(&Json::Null));
      println!(
         "  {}: {}x{} cells at ({}, {}), font {}, typing {}, speed-up {}",
         own("key"),
         shown("width"),
         shown("height"),
         shown("x"),
         shown("y"),
         own("font"),
         shown("typing"),
         shown("speedup")
      );
   }

   match boxes::legacy_styles(&data).len() {
      0 => {}
      count => println!(
         "  {count} editor-data styles of older studios (`text-box migrate` makes them text_box assets)"
      ),
   }

   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_style(given)?;
   let data = document.data();
   let style = boxes::find(&data, &key)?;
   println!("{}", PRINTED.format(style));
   println!("window storage: {}", box_fields::storage(style).text());
   let fonts = asset_tables::font_keys(&data, document.folder());
   let problems = boxes::check(style, None, Some(&fonts), document.folder())?;

   for problem in &problems {
      println!("{problem}");
   }

   Ok(u8::from(
      problems.iter().any(|problem| problem.starts_with(ERROR_MARK)),
   ))
}

fn fields(_: &Arguments) -> Outcome<u8> {
   for field in box_fields::fields().iter() {
      let allowed = if field.words.is_empty() {
         format!("{}-{}", field.low, field.high)
      } else {
         field.words.join("|")
      };
      let default = if field.is_optional {
         let what = if field.name == "char_block" {
            "the layer's"
         } else {
            "none"
         };
         format!("left out: {what}")
      } else {
         plain(&field.default)
      };
      println!(
         "  {}.{:16} {allowed:22} default {default:<16} {}",
         field.group.key(),
         field.name,
         field.description
      );
   }

   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let like = given.maybe("like").filter(|like| !like.is_empty());
   let like = like.map(boxes::full_key).transpose()?;
   edit_and_save(&document, "Add text box", |data| {
      boxes::add_style(data, given.text("key"), given.maybe("font"), like.as_deref())
   })?;
   Ok(0)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_style(given)?;
   edit_and_save(&document, "Remove text box", |data| {
      boxes::remove_style(data, &key)
   })?;
   Ok(0)
}

/// The parts of a list written with commas.
fn listed(text: &str) -> Vec<&str> {
   text
      .split(',')
      .map(stripped)
      .filter(|part| !part.is_empty())
      .collect()
}

fn read_number(text: &str) -> Option<i64> {
   whole_number(text, BY_PREFIX).and_then(|number| i64::try_from(number).ok())
}

/// The value a command gives a setting, as the manifest holds it.
fn setting_value(place: Place, name: &str, setting: &str, text: &str) -> Outcome<Option<Json>> {
   let own = unless_left_out(text).map(Json::from);

   if place.is_art(name) {
      return Ok(match (name, own) {
         (_, None) => None,
         ("palette", _) => Some(Json::array(listed(text))),
         ("arrow_image", _) => {
            let arrow = json::parse(text)
               .map_err(|problem| StudioError::new(format!("{} is no JSON: {problem}", repr_text(text))))?;
            Some(arrow).filter(|arrow| !arrow.is_null())
         }
         (_, own) => own,
      });
   }

   match place {
      Place::Group(group) => {
         let takes_number = box_fields::field(group, name).is_some_and(|field| field.words.is_empty());

         if own.is_none() || !takes_number {
            return Ok(own);
         }

         match read_number(text) {
            Some(number) => Ok(Some(number.into())),
            None => refuse!("{setting} is a number (or - to leave it out)"),
         }
      }
      Place::Preview if name == "colors" => Ok(Some(Json::array(listed(text)))),
      Place::Preview if name == "frame_entries" => {
         let mut entries = Vec::new();

         for part in listed(text) {
            match read_number(part) {
               Some(entry) => entries.push(entry),
               None => refuse!("invalid literal for int() with base 0: {}", repr_text(part)),
            }
         }

         Ok(Some(Json::array(entries)))
      }
      _ => Ok(own),
   }
}

fn set(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_style(given)?;
   let setting = given.text("setting");
   let (prefix, name) = setting.rsplit_once('.').unwrap_or(("", setting));
   let place = Place::of(prefix);
   let value = setting_value(place, name, setting, given.text("value"))?;
   edit_and_save(&document, "Text box", |data| {
      boxes::set_value(data, &key, place, name, value)
   })?;
   Ok(0)
}

fn control_font(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_style(given)?;
   edit_and_save(&document, "Font control", |data| {
      boxes::set_control_font(
         data,
         &key,
         given.whole("number"),
         unless_left_out(given.text("font")),
      )
   })?;
   let data = document.data();
   let fonts = boxes::find(&data, &key)?.get("fonts");
   println!("{}", fonts.map_or("{}".to_string(), format_flat));
   Ok(0)
}

/// The fonts of a style: its own, when the manifest has it, and the ones its font control chooses.
type StyleFonts = (Option<Rc<CompiledFont>>, BTreeMap<i64, Rc<CompiledFont>>);

fn style_fonts(document: &Document, style: &Json, context: &TextContext) -> Outcome<StyleFonts> {
   let files: BTreeMap<String, _> = asset_tables::fonts(&document.data(), document.path())
      .into_iter()
      .collect();
   let compiled = |key: &str| files.get(key).map(|file| context.font(file)).transpose();
   let font = style.text("font").map(compiled).transpose()?.flatten();
   let mut controls = BTreeMap::new();

   for (number, key) in control_fonts(style) {
      if let Some(font) = compiled(&key)? {
         controls.insert(number, font);
      }
   }

   Ok((font, controls))
}

/// The codes of the text a command names.
fn text_codes(given: &Arguments, context: &TextContext) -> Outcome<Option<Vec<u8>>> {
   if let Some([table, key]) = given.maybe_list("table").as_deref() {
      let table = tables::open(Path::new(table))?;
      let text = tables::entry(&table.data(), key)?.text;
      return context.encode(&text, key).map(Some);
   }

   let text = given.maybe("text").filter(|text| !text.is_empty());
   text
      .map(|text| context.encode(&with_line_ends(text), "preview"))
      .transpose()
}

/// A text typed in a style as a command asks; nothing without a font or a text.
fn typed(given: &Arguments, document: &Document, style: &Json) -> Outcome<Option<Run>> {
   let context = context(given.text("manifest"), given)?;
   let (font, controls) = style_fonts(document, style, &context)?;
   let codes = text_codes(given, &context)?;
   let Some((font, codes)) = font.zip(codes) else {
      return Ok(None);
   };
   let keys = KeyPolicy::of(given.text("keys")).unwrap_or_default();
   let placeholders: PlaceholderCodes = context.placeholder_codes()?;
   Ok(Some(box_preview::typing(
      style,
      &BoxFonts { font, controls },
      &codes,
      keys,
      &placeholders,
      document.folder(),
   )))
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_style(given)?;
   let data = document.data();
   let style = boxes::find(&data, &key)?;
   let run = typed(given, &document, style)?;
   let shown = run.as_ref().map(|run| {
      let frame = match given.maybe_whole("frame") {
         Some(frame) => usize::try_from(frame).unwrap_or(0),
         None => box_preview::stop_frame(run, given.whole("screen")),
      };
      (run, frame)
   });
   let picture = box_preview::picture(style, shown, document.folder())?;
   write_picture(given.text("output"), &picture.image, given.whole("scale"))?;
   Ok(0)
}

fn timeline(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_style(given)?;
   let data = document.data();
   let style = boxes::find(&data, &key)?;
   let Some(run) = typed(given, &document, style)? else {
      println!("error: the style needs a font of the manifest and a text (--text or --table)");
      return Ok(1);
   };
   let shown = |name: &str| plain(&box_fields::value(style, FieldGroup::Window, name));
   println!(
      "{key}: typing {} (frames_per_char {}, char_delay {}, lead {}), speed-up {}, keys {}",
      shown("typing"),
      shown("frames_per_char"),
      shown("char_delay"),
      shown("lead_frames"),
      shown("speedup"),
      given.text("keys")
   );
   println!("  {}", run.describe());

   if !run.presses.is_empty() {
      let presses: Vec<String> = run.presses.iter().map(ToString::to_string).collect();
      println!("  presses at {}", presses.join(", "));
   }

   Ok(0)
}

fn print_menu_fields() {
   for field in menus::fields() {
      let allowed = if !field.words.is_empty() {
         field.words.join("|")
      } else if field.kind == MenuFieldKind::Number {
         format!("{}-{}", field.low, field.high)
      } else {
         field.kind.name().to_string()
      };
      println!(
         "  {:16} {allowed:28} default {:<10} {}",
         field.name,
         plain(&field.default),
         field.description
      );
   }
}

/// The value a command gives a menu's setting, as the manifest holds it.
fn menu_value(name: &str, text: &str) -> Outcome<Option<Json>> {
   let Some(field) = menus::field(name) else {
      refuse!(
         "no menu setting {} (`text-box menu - - fields` lists them)",
         repr_text(name)
      );
   };

   match (unless_left_out(text), field.kind) {
      (None, _) => Ok(None),
      (Some(text), MenuFieldKind::Number) => match read_number(text) {
         Some(number) => Ok(Some(number.into())),
         None => refuse!("menu {name} is a number"),
      },
      (Some(text), MenuFieldKind::Keys) => Ok(Some(Json::array(listed(text)))),
      (Some(text), _) => Ok(Some(text.into())),
   }
}

fn menu(given: &Arguments) -> Outcome<u8> {
   let action = given.text("action");

   if action == "fields" {
      print_menu_fields();
      return Ok(0);
   }

   let (document, key) = open_style(given)?;

   match action {
      "on" | "off" => edit_and_save(&document, "Menu", |data| {
         menus::set_menu(data, &key, action == "on")
      })?,
      "set" => {
         let name = given.maybe("name").filter(|name| !name.is_empty());
         let Some((name, text)) = name.zip(given.maybe("value")) else {
            refuse!("text-box menu MANIFEST KEY set NAME VALUE");
         };
         let value = menu_value(name, text)?;
         edit_and_save(&document, "Menu", |data| {
            menus::set_value(data, &key, name, value)
         })?;
      }
      _ => {}
   }

   for line in menus::lines(boxes::find(&document.data(), &key)?) {
      println!("{line}");
   }

   Ok(0)
}

/// The texts of a manifest's tables some options name, as far as the tables have them.
fn table_texts(document: &Document, options: &[String]) -> Outcome<BTreeMap<String, String>> {
   let named: Vec<&String> = options
      .iter()
      .filter(|option| option.starts_with(TEXT_PREFIX))
      .collect();
   let mut texts = BTreeMap::new();
   // A table's file is often named after the first part of its keys: those are looked in first.
   let begins_a_key = |path: &Path| {
      let stem = path.file_stem().unwrap_or_default().to_string_lossy();
      named
         .iter()
         .any(|key| key[TEXT_PREFIX.len()..].split('.').next() == Some(&stem))
   };
   let mut files = asset_tables::tables(&document.data(), document.path());
   files.sort_by_key(|table| !begins_a_key(&table.path));

   for file in files {
      if named.iter().all(|key| texts.contains_key(*key)) {
         break;
      }

      let table = tables::open(&file.path)?;

      for &key in &named {
         let has_it = table.data().get("texts").is_some_and(|texts| texts.has(key));

         if has_it && !texts.contains_key(key) {
            texts.insert(key.clone(), tables::entry(&table.data(), key)?.text);
         }
      }
   }

   Ok(texts)
}

/// Runs the menu a command names. Its options change only the preview, not the manifest.
fn run_menu(given: &Arguments) -> Outcome<(DocumentRef, String, MenuRun)> {
   let (document, key) = open_style(given)?;
   let mut style = boxes::find(&document.data(), &key)?.clone();

   if !menus::has_menu(&style) {
      refuse!("{key} has no menu (`text-box menu ... on`)");
   }

   let preview = style.object_or_new("editor").object_or_new("menu_preview");

   if let Some(kind) = given.maybe("kind") {
      preview.set("kind", kind);
   }

   for name in ["shown", "columns"] {
      if let Some(number) = given.maybe_whole(name) {
         preview.set(name, number);
      }
   }

   if let Some(script) = given.maybe("keys") {
      preview.set("script", script);
   }

   if let Some(items) = given.maybe("items") {
      let items = items.split('|').map(stripped).filter(|item| !item.is_empty());
      preview.set("items", Json::array(items));
   }

   let context = context(given.text("manifest"), given)?;
   let (font, _) = style_fonts(&document, &style, &context)?;
   let Some(font) = font else {
      refuse!("{key}'s font is no font of the manifest");
   };
   let shown = menus::preview_data(&style);
   let mut options: Vec<String> = shown.entries("items").iter().map(plain).collect();

   if options.is_empty() && shown.text("kind") == Some("yes_no") {
      options = YES_NO_ITEMS.map(str::to_string).to_vec();
   }

   let texts = table_texts(&document, &options)?;
   let items: Vec<Vec<u8>> = options
      .iter()
      .map(|option| context.encode(texts.get(option).unwrap_or(option), "menu option"))
      .collect::<Outcome<_>>()?;
   let run = menu_run::run(
      &style,
      &font,
      items,
      &context.placeholder_codes()?,
      document.folder(),
   )?;
   Ok((document, key, run))
}

fn print_menu_run(given: &Arguments) -> Outcome<u8> {
   let (_, key, run) = run_menu(given)?;
   let listed = |numbers: &[i64]| {
      let numbers: Vec<String> = numbers.iter().map(ToString::to_string).collect();
      numbers.join(" ")
   };
   println!("{key}: {}", run.describe());
   println!("  cursor by frame: {}", listed(&run.cursors));

   if run.scrolls.iter().any(|&scroll| scroll != 0) {
      println!("  scroll by frame: {}", listed(&run.scrolls));
   }

   Ok(0)
}

fn menu_preview(given: &Arguments) -> Outcome<u8> {
   let (document, _, run) = run_menu(given)?;
   let last = run.frames.len() as i64 - 1;
   let frame = given.maybe_whole("frame").unwrap_or(last);
   let picture = menu_run::picture(&run, frame, document.folder())?;
   write_picture(given.text("output"), &picture.image, given.whole("scale"))?;
   Ok(0)
}

fn migrate(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;

   if boxes::legacy_styles(&document.data()).is_empty() {
      println!("no editor-data styles");
      return Ok(0);
   }

   let migrated = edit_and_save(&document, "Text box assets", |data| Ok(boxes::migrate(data)))?;

   for style in migrated {
      let note = if style.dropped.is_empty() {
         String::new()
      } else {
         format!(" (left out: {})", style.dropped.join(", "))
      };
      println!("  {} -> {}{note}", style.name, style.key);
   }

   Ok(0)
}

fn apply(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_style(given)?;
   let (width, lines) = boxes::fitted_box(boxes::find(&document.data(), &key)?)?;
   let table = tables::open(Path::new(given.text("table")))?;
   let own = tables::box_of(&table.data());
   let font = given.maybe("font_name").or(own.text("font"));
   edit_and_save(&table, "Box", |data| {
      tables::set_box(data, table.path(), font, Some(width), Some(lines))
   })?;
   println!("{}", format_flat(&tables::box_of(&table.data())));
   Ok(0)
}
