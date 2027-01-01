//! Runs a list of compiler calls and prints what each gives, to compare the compilers with the engine's.

use std::path::Path;
use std::rc::Rc;

use studio_core::compilers::assets::{self, AssetSources};
use studio_core::compilers::field_placeholders::FieldPlaceholders;
use studio_core::compilers::font_compiler::{self, CompiledFont};
use studio_core::compilers::text_encoder::{self, CodePage, Markup, Placeholders};
use studio_core::json::{self, Json};
use studio_core::{Outcome, StudioError, refuse};

use crate::{animation_calls, asset_dump, bestiary_dump, extension_dump, field_calls, script_dump};

/// Runs the calls of a JSON file: a list of objects with "call" and its arguments. Prints a line per call, "ok" with
/// the result or "error" with the message.
pub fn run(file: &str) -> Outcome<bool> {
   let text = std::fs::read_to_string(file).map_err(|e| StudioError::new(format!("{file}: {e}")))?;
   let calls = json::parse(&text)?;

   for call in calls.as_array().into_iter().flatten() {
      let line = match one(call) {
         Ok(result) => Json::object([("ok", result)]),
         Err(problem) => Json::object([("error", problem.message().into())]),
      };
      println!("{}", json::format_flat(&line));
   }

   Ok(true)
}

fn argument<'a>(call: &'a Json, key: &str) -> &'a Json {
   const NOTHING: &Json = &Json::Null;
   call.get(key).unwrap_or(NOTHING)
}

fn code_page(call: &Json) -> Outcome<CodePage> {
   match argument(call, "page") {
      Json::Null => Ok((*text_encoder::default_page()?).clone()),
      Json::Text(path) => CodePage::load(Path::new(path)),
      data => CodePage::new(data, "page"),
   }
}

fn one(call: &Json) -> Outcome<Json> {
   let page = || code_page(call);
   let text = |key| call.text(key).unwrap_or_default();

   match text("call") {
      "page" => {
         let page = page()?;
         let (first, count) = page.font_span();
         Ok(Json::object([
            ("id", page.id.clone().into()),
            ("name", page.name.clone().into()),
            ("characters", Json::array(page.characters.values().cloned())),
            (
               "codes",
               Json::array(page.glyph_codes().into_iter().map(usize::from)),
            ),
            (
               "named",
               Json::array(page.named_codes().into_iter().map(usize::from)),
            ),
            ("span", Json::array([usize::from(first), count])),
         ]))
      }
      "missing" => Ok(Json::array(page()?.missing(text("text")))),
      "encode" => {
         let allowed: Vec<&str> = call.entries("allowed").iter().filter_map(Json::as_text).collect();
         let known: Option<Outcome<Placeholders>> = call
            .list("field")
            .map(|names| text_encoder::field_placeholders(names, "placeholders"));
         let known = known.transpose()?;
         let markup = Markup {
            allowed: &allowed,
            known: known.as_ref(),
            terms: call.given("terms"),
            controls: argument(call, "controls").as_bool().unwrap_or(false),
         };
         let has_markup = argument(call, "markup").as_bool().unwrap_or(true);
         let page = page()?;
         let codes = page.encode(call.get("text"), "here", has_markup.then_some(&markup))?;
         let shown = page.decode(&codes, known.as_ref());
         Ok(Json::Array(vec![
            Json::array(codes.into_iter().map(usize::from)),
            shown.into(),
         ]))
      }
      "encode_field" => {
         let known = text_encoder::field_placeholders(call.entries("field"), "placeholders")?;
         let codes = page()?.encode_field(call.get("text"), "here", &known, call.given("terms"))?;
         Ok(Json::array(codes.into_iter().map(usize::from)))
      }
      "placeholders" => {
         let field = FieldPlaceholders::new(argument(call, "manifest"), Rc::new(page()?), None)?;
         let bindings = field.bindings.iter().map(|(name, binding)| {
            Json::Array(vec![
               name.as_str().into(),
               usize::from(field.codes[name.as_str()]).into(),
               binding.kind.key().into(),
               binding.width.into(),
            ])
         });
         let bindings = Json::array(bindings);
         let codes = field.encode(call.get("text"), "here")?;
         Ok(Json::Array(vec![
            bindings,
            Json::array(codes.into_iter().map(usize::from)),
         ]))
      }
      "assets" => {
         let page = Rc::new(page()?);
         let field = call
            .given("scripts")
            .map(|manifest| FieldPlaceholders::new(manifest, page.clone(), None));
         let field = field.transpose()?;
         let sources = AssetSources {
            field: field.as_ref(),
            language: call.text("language"),
            ..AssetSources::new(call.text("folder").map(Path::new), &page)
         };
         assets::compile_manifest(argument(call, "manifest"), &sources)
            .map(|compiled| asset_dump::of(&compiled))
      }
      "font" => Ok(font(&font_compiler::compile_font_file(
         Path::new(text("path")),
         &page()?,
      )?)),
      "fixed_font" => {
         let mut glyphs = font_compiler::parse_characters(Path::new(text("path")))?;

         for more in call.entries("more").iter().filter_map(Json::as_text) {
            font_compiler::merge(
               &mut glyphs,
               font_compiler::parse_characters(Path::new(more))?,
               Path::new(more),
            )?;
         }

         let laid = font_compiler::layout(&glyphs, &page()?)?;
         let cells = laid.glyphs.iter().map(|rows| {
            let packed = rows
               .as_ref()
               .map(|rows| font_compiler::pack_pixels(font_compiler::render(rows).into_iter().flatten()));
            packed.map(|bytes| Json::array(bytes.into_iter().map(usize::from)))
         });
         Ok(Json::Array(vec![
            usize::from(laid.first).into(),
            Json::array(cells),
         ]))
      }
      "bestiary" => bestiary_dump::run(call),
      "scripts" => script_dump::run(call),
      "vm_extensions" => extension_dump::run(call),
      other => match animation_calls::one(other, call).or_else(|| field_calls::one(other, call)) {
         Some(result) => result,
         None => refuse!("no such call: {other}"),
      },
   }
}

/// A compiled font with the names the engine's compiler uses.
pub fn font(font: &CompiledFont) -> Json {
   let bytes = |bytes: &[u8]| Json::array(bytes.iter().map(|&byte| usize::from(byte)));
   Json::object([
      ("first", usize::from(font.first).into()),
      ("count", font.count().into()),
      ("cell", Json::array([font.cell.0, font.cell.1])),
      ("line_height", font.line_height.into()),
      ("letter_spacing", font.letter_spacing.into()),
      ("glyph_height", font.glyph_height.into()),
      ("widths", bytes(&font.widths)),
      (
         "glyphs",
         Json::array(font.glyphs.iter().map(|glyph| bytes(glyph))),
      ),
      (
         "codes",
         Json::array(font.codes.iter().map(|&code| usize::from(code))),
      ),
   ])
}
