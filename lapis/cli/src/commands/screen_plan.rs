//! `capsule-studio screen-plan ...`: the plans of full-screen scenes.

use std::path::Path;

use studio_core::compilers::png_file;
use studio_core::documents::{ASSETS_SCHEMA, Document, DocumentRef};
use studio_core::json::{Json, repr};
use studio_core::screens::plan::display::{ViewOptions, render};
use studio_core::screens::plan::export::export_header;
use studio_core::screens::plan::fades::{
   self, EXIT_CALLS, PRESETS, TRANSITIONS, exit_frames, exit_of, fade_at, fade_frames, fade_of, fade_style,
   transition,
};
use studio_core::screens::plan::{self, FieldKind, Section, Severity, check, memory};
use studio_core::{Outcome, StudioError, refuse};

use super::common::{open_or_new, unless_left_out, write_text};
use super::screen_graphics::{assignments, json_or_text};
use crate::parser::{Arguments, Parser};

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "screen-plan",
      "screen plans: layers, windows, sprites, transitions",
   );
   group.commands_named("ACTION");

   let command = group.command("list", "the plans of an asset manifest");
   command.argument("manifest");
   command.run(list);

   let command = group.command("new", "a new plan in the manifest's screens/ folder");
   command.argument("manifest");
   command
      .argument("name")
      .help("snake_case (the export's namespace)");
   command.run(new);

   let command = group.command("fields", "the fields of a section's items");
   section_argument(command);
   command.run(fields);

   let later = "with the templates applied later (layers::init())";
   let command = group.command("show", "the plan");
   command.argument("plan");
   command.argument("--later").flag().help(later);
   command.run(show);

   let command = group.command("check", "what would go wrong on the GBA");
   command.argument("plan");
   command.argument("--later").flag().help(later);
   command.run(check_plan);

   let command = group.command("vram", "background and sprite memory as the plan uses it");
   command.argument("plan");
   command.argument("--later").flag().help(later);
   command.run(video_memory);

   let command = group.command("add", "an item: SECTION FIELD=VALUE ...");
   command.argument("plan");
   section_argument(command);
   command.argument("fields").any();
   command.run(add);

   let command = group.command("set", "an item's fields: SECTION INDEX FIELD=VALUE ...");
   command.argument("plan");
   section_argument(command);
   command.argument("index").whole();
   command.argument("fields").some();
   command.run(set);

   let command = group.command("remove", "an item");
   command.argument("plan");
   section_argument(command);
   command.argument("index").whole();
   command.run(remove);

   let command = group.command("move", "an item up or down its list (load and creation order)");
   command.argument("plan");
   section_argument(command);
   command.argument("index").whole();
   command.argument("direction").choices(["up", "down"]);
   command.run(move_item);

   let command = group.command("mode", "the display mode 0-2");
   command.argument("plan");
   command.argument("mode").whole();
   command.run(mode);

   let command = group.command(
      "steps",
      "the frame order (screen::Step words: tasks, build_oam ...)",
   );
   command.argument("plan");
   command.argument("steps").any();
   command.run(steps);

   let presets = PRESETS.map(|(word, _)| word).join(", ");
   let command = group.command(
      "transition",
      format!("open / in / out: a preset ({presets}) or a fade object as JSON"),
   );
   command.argument("plan");
   command.argument("which").choices(TRANSITIONS);
   command.argument("value");
   command.run(set_transition);

   let command = group.command(
      "fade-style",
      "the fade style as JSON (step, finish_calls, alternate, rounding), or - for the engine's kHandheldFade",
   );
   command.argument("plan");
   command.argument("value");
   command.run(set_fade_style);

   let command = group.command(
      "exit",
      "how the screen leaves: close, close_now, replace NEXT or replace_now NEXT, and its frames; no CALL: show them",
   );
   command.argument("plan");
   command.argument("call").optional().choices(EXIT_CALLS);
   command
      .argument("next")
      .optional()
      .default("")
      .help("replace / replace_now: the next screen's plan name");
   command.run(exit);

   let command = group.command(
      "frames",
      "a transition call by call: the BG and OBJ blend amounts",
   );
   command.argument("plan");
   command.argument("which").choices(TRANSITIONS);
   command.run(frames);

   let command = group.command("render", "the screen as the GBA shows it, to a PNG");
   command.argument("plan");
   command.argument("out");
   command.argument("--later").flag();
   command
      .argument("--guides")
      .flag()
      .help("window outlines and sprite boxes");
   command
      .argument("--transition")
      .choices(TRANSITIONS)
      .help("at a call of this transition");
   command
      .argument("--call")
      .whole()
      .default(0)
      .help("the transition's call (0 = its first)");
   command.run(draw);

   let command = group.command("export", "the plan's C++ tables as a header");
   command.argument("plan");
   command.argument("out").help("NAME.h");
   command.run(export);
}

fn section_argument(command: &mut Parser) {
   command
      .argument("section")
      .choices(Section::ALL.map(Section::key));
}

fn section(given: &Arguments) -> Outcome<Section> {
   let key = given.text("section");
   Section::of_key(key).ok_or_else(|| StudioError::new(format!("no section {key}")))
}

/// The plan a command names and the manifest whose graphics it shows.
fn open(given: &Arguments) -> Outcome<(DocumentRef, DocumentRef)> {
   let path = Path::new(given.text("plan"));
   let plan = plan::open(path)?;
   let manifest = plan::manifest_path(&plan);

   if !manifest.is_file() {
      refuse!(
         "{} names {}, which is not there",
         path.file_name().unwrap_or_default().to_string_lossy(),
         repr(plan.data().get("assets").unwrap_or(&Json::Null))
      );
   }

   Ok((plan, Document::open(&manifest, ASSETS_SCHEMA)?))
}

/// Changes a plan, saves it and prints its problems; first what the change says.
fn edit(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut Json) -> Outcome<Option<String>>,
) -> Outcome<DocumentRef> {
   let (plan, manifest) = open(given)?;

   if let Some(text) = plan.edit(label, change)? {
      println!("{text}");
   }

   plan.save()?;
   print_problems(&check(&plan.data(), Some(&manifest), false)?);
   Ok(plan)
}

fn print_problems(problems: &[plan::Problem]) {
   if problems.is_empty() {
      println!("no problems");
   }

   for problem in problems {
      println!("{problem}");
   }
}

fn field_words(given: &Arguments) -> Outcome<Vec<(String, Json)>> {
   let fields = assignments(&given.list("fields"))?;
   Ok(fields
      .into_iter()
      .map(|(name, value)| (name, value.into()))
      .collect())
}

fn list(given: &Arguments) -> Outcome<u8> {
   let manifest = open_or_new(Path::new(given.text("manifest")), ASSETS_SCHEMA)?;
   let files = plan::plan_files(&manifest);

   if files.is_empty() {
      println!("no screen plans");
   }

   let folder = studio_core::compilers::manifest_paths::resolved(manifest.folder());

   for file in files {
      println!("{}", file.strip_prefix(&folder).unwrap_or(&file).display());
   }

   Ok(0)
}

fn new(given: &Arguments) -> Outcome<u8> {
   let manifest = open_or_new(Path::new(given.text("manifest")), ASSETS_SCHEMA)?;
   let plan = plan::create(&manifest, given.text("name"))?;
   println!("wrote {}", plan.path().display());
   Ok(0)
}

fn fields(given: &Arguments) -> Outcome<u8> {
   for field in section(given)?.fields() {
      let default = match field.kind {
         FieldKind::Asset(_) => "''".to_string(),
         _ => repr(&field.default()),
      };
      println!(
         "{:16} {:24} default {default}: {}",
         field.key,
         field.allowed()?,
         field.description
      );
   }

   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let (plan, _) = open(given)?;

   for line in plan::describe(&plan.data())? {
      println!("{line}");
   }

   Ok(0)
}

fn check_plan(given: &Arguments) -> Outcome<u8> {
   let (plan, manifest) = open(given)?;
   let problems = check(&plan.data(), Some(&manifest), given.flag("later"))?;
   print_problems(&problems);
   let has_errors = problems.iter().any(|problem| problem.severity == Severity::Error);
   Ok(u8::from(has_errors))
}

fn video_memory(given: &Arguments) -> Outcome<u8> {
   let (plan, manifest) = open(given)?;
   let lines = memory::memory_lines(&plan.data(), &manifest, given.flag("later"))?;
   println!("{}", lines.join("\n"));
   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let section = section(given)?;
   open(given)?;
   let fields = field_words(given)?;
   edit(given, &format!("Add {}", section.key()), |plan| {
      let place = plan::add_item(plan, section, None, fields)?;
      Ok(Some(format!("{} {place}", section.key())))
   })?;
   Ok(0)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let section = section(given)?;
   open(given)?;
   let fields = field_words(given)?;
   edit(given, &format!("Set {}", section.key()), |plan| {
      plan::set_item(plan, section, given.whole("index"), &fields)?;
      Ok(None)
   })?;
   Ok(0)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let section = section(given)?;
   edit(given, &format!("Remove {}", section.key()), |plan| {
      plan::remove_item(plan, section, given.whole("index"))?;
      Ok(None)
   })?;
   Ok(0)
}

fn move_item(given: &Arguments) -> Outcome<u8> {
   let section = section(given)?;
   let by = if given.text("direction") == "up" { -1 } else { 1 };
   edit(given, &format!("Move {}", section.key()), |plan| {
      let place = plan::move_item(plan, section, given.whole("index"), by)?;
      Ok(Some(format!("{} {place}", section.key())))
   })?;
   Ok(0)
}

fn mode(given: &Arguments) -> Outcome<u8> {
   edit(given, "Display mode", |plan| {
      plan::set_mode(plan, given.whole("mode"))?;
      Ok(None)
   })?;
   Ok(0)
}

fn steps(given: &Arguments) -> Outcome<u8> {
   edit(given, "Frame steps", |plan| {
      plan::set_steps(plan, &given.list("steps"))?;
      Ok(None)
   })?;
   Ok(0)
}

fn set_transition(given: &Arguments) -> Outcome<u8> {
   let which = given.text("which");
   edit(given, &format!("Transition {which}"), |plan| {
      fades::set_transition(plan, which, json_or_text(given.text("value")))?;
      Ok(None)
   })?;
   Ok(0)
}

fn set_fade_style(given: &Arguments) -> Outcome<u8> {
   open(given)?;
   let style = unless_left_out(given.text("value")).map(json_or_text);
   let style = style.filter(|style| !style.is_null());

   if style.as_ref().is_some_and(|style| style.as_object().is_none()) {
      refuse!("the fade style is a JSON object, or -");
   }

   edit(given, "Fade style", |plan| {
      fades::set_fade_style(plan, style.as_ref())?;
      Ok(None)
   })?;
   Ok(0)
}

fn exit(given: &Arguments) -> Outcome<u8> {
   let plan = match given.maybe("call") {
      Some(call) => edit(given, "Exit", |plan| {
         fades::set_exit(plan, call, given.text("next"))?;
         Ok(None)
      })?,
      None => open(given)?.0,
   };
   println!("exit: {}", exit_of(&plan.data()).text());

   for (frame, what) in exit_frames(&plan.data())? {
      println!("  frame {frame}: {what}");
   }

   Ok(0)
}

fn frames(given: &Arguments) -> Outcome<u8> {
   let (plan, _) = open(given)?;
   let which = given.text("which");
   let fade = fade_of(&transition(&plan.data(), which))?;
   let frames = fade_frames(fade.as_ref(), &fade_style(&plan.data())?);

   if frames.is_empty() {
      println!("{which}: no fade");
      return Ok(0);
   }

   for (call, amounts) in frames.iter().enumerate() {
      println!("call {call}: BG {}, OBJ {}", amounts.background, amounts.objects);
   }

   println!("{} calls", frames.len());
   Ok(0)
}

fn draw(given: &Arguments) -> Outcome<u8> {
   let (plan, manifest) = open(given)?;
   let fade = given
      .maybe("transition")
      .map(|which| fade_at(&plan.data(), which, given.whole("call")))
      .transpose()?
      .flatten();
   let options = ViewOptions {
      with_later: given.flag("later"),
      fade,
      has_guides: given.flag("guides"),
   };
   let picture = render(&plan.data(), &manifest, &options)?;
   let path = given.text("out");
   png_file::write(Path::new(path), &picture)?;
   println!("wrote {path} ({}x{})", picture.w, picture.h);
   Ok(0)
}

fn export(given: &Arguments) -> Outcome<u8> {
   let (plan, _) = open(given)?;
   let file = Path::new(given.text("plan"))
      .file_name()
      .unwrap_or_default()
      .to_string_lossy();
   let path = given.text("out");
   write_text(path, &export_header(&plan.data(), &file)?)?;
   println!("wrote {path}");
   Ok(0)
}
