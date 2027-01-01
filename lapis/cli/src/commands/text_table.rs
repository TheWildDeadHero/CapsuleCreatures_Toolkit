//! `capsule-studio text-table ...`: a language's texts.

use std::path::Path;

use studio_core::Outcome;
use studio_core::compilers::manifest_paths::resolved;
use studio_core::documents::DocumentRef;
use studio_core::json::{Json, Layout, format_flat, plain, repr};
use studio_core::texts::context::TextContext;
use studio_core::texts::tables::{self, TextFit};

use super::common::{self, edit_and_save, unless_left_out, with_line_ends};
use crate::parser::{Arguments, Parser};

/// Characters of a text a list shows.
const LISTED_CHARACTERS: usize = 60;

/// Lines a fit report shows.
const LINES_SHOWN: usize = 40;

/// How Python prints a manifest for a program to read.
pub const PRINTED: Layout = Layout {
   indent: Some(1),
   ascii: true,
};

/// Adds the options that say what texts are encoded with.
pub fn context_arguments(command: &mut Parser) {
   command
      .argument("--code-page")
      .help("the game's code page (default: the project's, or the *.codepage.json beside)");
   command.argument("--scripts").help(
      "the scripts manifest whose field placeholders encode the texts (default: the project's, or the \
       scripts.json naming the asset manifest)",
   );
}

/// What the texts of a file are encoded with.
pub fn context(path: &str, given: &Arguments) -> Outcome<TextContext> {
   let named = |name: &str| {
      given
         .maybe(name)
         .filter(|path| !path.is_empty())
         .map(|path| resolved(Path::new(path)))
   };
   let (scripts, page) = (named("scripts"), named("code_page"));
   TextContext::for_file(&resolved(Path::new(path)), scripts.as_deref(), page.as_deref())
}

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("text-table", "text tables (capsule.texts/1)");
   group.commands_named("ACTION");

   let command = group.command("list", "the table's texts (key, wrap, font, start)");
   command.argument("table");
   command.argument("--json").flag();
   command.run(list);

   let command = group.command("show", "one text with its lines measured against the box");
   command.argument("table");
   command.argument("key");
   context_arguments(command);
   command.run(show);

   let command = group.command("set", "change a text");
   command.argument("table");
   command.argument("key");
   let source = command.group(true);
   command
      .argument("--text")
      .within(source)
      .help("the text (\\n for a newline)");
   command
      .argument("--file")
      .within(source)
      .help("read it from a UTF-8 file ('-' for stdin)");
   command.run(set);

   let command = group.command(
      "wrap",
      "a text's wrap mode: original (authored breaks, checked) or auto (broken to the box)",
   );
   command.argument("table");
   command.argument("key");
   command.argument("mode");
   command.run(|given| {
      edit(given, "Wrap", |data, file| {
         tables::set_wrap(data, file, given.text("key"), given.text("mode"))
      })
   });

   let command = group.command("font", "the font a text is fitted in (- for the box's)");
   command.argument("table");
   command.argument("key");
   command.argument("font");
   command.run(|given| {
      edit(given, "Font", |data, file| {
         tables::set_text_font(data, file, given.text("key"), unless_left_out(given.text("font")))
      })
   });

   let command = group.command("add", "add a text");
   command.argument("table");
   command.argument("key");
   command.argument("text").optional().default("");
   command.argument("--wrap");
   command.run(|given| {
      edit(given, "Add text", |data, file| {
         let text = with_line_ends(given.text("text"));
         tables::add_text(data, file, given.text("key"), &text, given.maybe("wrap"), &[])
      })
   });

   let command = group.command("remove", "remove a text");
   command.argument("table");
   command.argument("key");
   command.run(|given| {
      edit(given, "Remove text", |data, _| {
         tables::remove_text(data, given.text("key"))
      })
   });

   let command = group.command("rename", "rename a text's key");
   command.argument("table");
   command.argument("old");
   command.argument("new");
   command.run(|given| {
      edit(given, "Rename text", |data, _| {
         tables::rename_text(data, given.text("old"), given.text("new"), &[])
      })
   });

   let command = group.command("box", "show or set the table's box");
   command.argument("table");
   command.argument("--font");
   command.argument("--width").whole();
   command.argument("--lines").whole();
   command.run(text_box);

   let command = group.command(
      "fit",
      "check every authored text against the box (exit 1 when a line is wider)",
   );
   command.argument("table");
   command.argument("--json").flag();
   context_arguments(command);
   command.run(fit);

   let command = group.command(
      "language",
      "set the table's language (- leaves it out: the table is in every language)",
   );
   command.argument("table");
   command.argument("language");
   command.run(language);

   let command = group.command(
      "controls",
      "the control codes a text may use, with their arguments",
   );
   command.run(controls);
}

fn open(given: &Arguments) -> Outcome<DocumentRef> {
   tables::open(Path::new(given.text("table")))
}

fn edit(given: &Arguments, label: &str, change: impl FnOnce(&mut Json, &Path) -> Outcome<()>) -> Outcome<u8> {
   let document = open(given)?;
   edit_and_save(&document, label, |data| change(data, document.path()))?;
   Ok(0)
}

fn name_of(document: &DocumentRef) -> String {
   let name = document.path().file_name().unwrap_or_default();
   name.to_string_lossy().into_owned()
}

/// A text on one line, cut when it is long.
fn shortened(text: &str) -> String {
   let line = text.replace('\n', "\\n");

   match line.char_indices().nth(LISTED_CHARACTERS) {
      Some((end, _)) => format!("{}...", &line[..end]),
      None => line,
   }
}

fn list(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let data = document.data();
   let rows = tables::rows(&data);

   if given.flag("json") {
      let rows = rows.iter().map(|row| {
         Json::object([
            ("key", row.key.as_str().into()),
            ("text", row.text.as_str().into()),
            ("wrap", row.wrap.as_str().into()),
            ("font", row.font.as_deref().into()),
         ])
      });
      let layout = Layout {
         ascii: false,
         ..PRINTED
      };
      println!("{}", layout.format(&Json::array(rows)));
      return Ok(0);
   }

   println!(
      "{}: language {}, {} texts, box {}",
      name_of(&document),
      repr(data.get("language").unwrap_or(&Json::Null)),
      rows.len(),
      plain(&tables::box_of(&data))
   );

   for row in rows {
      let font = row
         .font
         .filter(|font| !font.is_empty())
         .map_or(String::new(), |font| format!(", {font}"));
      println!("  {}  [{}{font}]  {}", row.key, row.wrap, shortened(&row.text));
   }

   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let data = document.data();
   let row = tables::entry(&data, given.text("key"))?;
   let font = row
      .font
      .as_deref()
      .filter(|font| !font.is_empty())
      .map_or(String::new(), |font| format!(", font {font}"));
   println!("{} [{}{font}]", row.key, row.wrap);
   println!("{}", row.text);
   let context = context(given.text("table"), given)?;
   let fit = tables::check_text(&context, &data, document.path(), &row);

   if let Some(problem) = &fit.error {
      println!("error: {problem}");
   }

   for line in &fit.lines {
      let mark = if line.is_over() { " OVER" } else { "" };
      let note = if line.has_placeholders {
         " (placeholders measured without their text)"
      } else {
         ""
      };
      println!(
         "  line {}: {}/{} px{mark}{note}  {}",
         line.number, line.width, line.box_width, line.text
      );
   }

   Ok(0)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let text = match given.maybe("file") {
      Some(file) => common::read_text(file)?,
      None => with_line_ends(given.text("text")),
   };
   edit(given, "Edit text", |data, file| {
      tables::set_text(data, file, given.text("key"), &text)
   })
}

fn text_box(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let own = tables::box_of(&document.data());
   let (font, width, lines) = (
      given.maybe("font"),
      given.maybe_whole("width"),
      given.maybe_whole("lines"),
   );

   if font.is_none() && width.is_none() && lines.is_none() {
      println!("{}", format_flat(&own));
      return Ok(0);
   }

   edit_and_save(&document, "Box", |data| {
      tables::set_box(
         data,
         document.path(),
         font.or(own.text("font")),
         width.or(own.integer("width")),
         lines.or(own.integer("lines")),
      )
   })?;
   Ok(0)
}

fn problem_json(fit: &TextFit) -> Json {
   let lines = fit.over().map(|line| {
      Json::object([
         ("line", line.number.into()),
         ("width", line.width.into()),
         ("box", line.box_width.into()),
         ("with_placeholders", line.has_placeholders.into()),
      ])
   });
   Json::object([
      ("key", fit.key.as_str().into()),
      ("error", fit.error.as_deref().into()),
      ("lines", Json::array(lines)),
   ])
}

fn fit(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let context = context(given.text("table"), given)?;
   let fit = tables::check_table(&context, &document.data(), document.path());
   let status = u8::from(!fit.problems.is_empty());

   if given.flag("json") {
      let report = Json::object([
         ("checked", fit.checked.into()),
         ("over", fit.over.into()),
         ("with_placeholders", fit.with_placeholders.into()),
         ("problems", Json::array(fit.problems.iter().map(problem_json))),
      ]);
      println!("{}", PRINTED.format(&report));
      return Ok(status);
   }

   println!(
      "{}: {} authored texts checked: {} lines wider than the box ({} lines with placeholders measured without \
       them)",
      name_of(&document),
      fit.checked,
      fit.over,
      fit.with_placeholders
   );
   let mut shown = 0;

   for problem in &fit.problems {
      if let Some(error) = problem.error.as_ref().filter(|error| !error.is_empty()) {
         println!("  error: {error}");
      }

      for line in problem.over() {
         if shown < LINES_SHOWN {
            println!(
               "  {} line {}: {}/{} px  {}",
               problem.key, line.number, line.width, line.box_width, line.text
            );
         }

         shown += 1;
      }
   }

   if shown > LINES_SHOWN {
      println!("  ... and {} more", shown - LINES_SHOWN);
   }

   Ok(status)
}

fn language(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   edit_and_save(&document, "Language", |data| {
      tables::set_language(data, document.path(), unless_left_out(given.text("language")))
   })?;
   println!(
      "{}: language {}",
      name_of(&document),
      document.data().get("language").map_or("-".to_string(), plain)
   );
   Ok(0)
}

fn controls(_: &Arguments) -> Outcome<u8> {
   for control in tables::controls() {
      let widths: Vec<String> = control
         .widths
         .iter()
         .map(|width| format!("{width} byte(s)"))
         .collect();
      let widths = if widths.is_empty() {
         "no arguments".to_string()
      } else {
         widths.join(", ")
      };
      println!(
         "  {:24} 0x{:02X}  {widths:28} {}",
         control.markup(&[]),
         control.code,
         control.description
      );
   }

   Ok(0)
}
