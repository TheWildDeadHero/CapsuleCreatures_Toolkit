//! `capsule-studio validate|sprite ...`: a manifest's assets.

use std::path::Path;

use studio_core::Outcome;
use studio_core::assets::manifest::{self, AssetFiles, AssetReport};
use studio_core::compilers::text_encoder;
use studio_core::documents::{ASSETS_SCHEMA, Document};

use crate::parser::{Arguments, Parser};

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let command = top.command(
      "validate",
      "compile every asset with the engine's compiler and report problems",
   );
   command.argument("manifest");
   command.argument("-q --quiet").flag().help("print problems only");
   command.run(validate);
}

/// Compiles an asset of a document.
pub fn report(document: &Document, key: &str) -> Outcome<AssetReport> {
   let page = text_encoder::default_page()?;
   let data = document.data();
   Ok(manifest::compile(
      &data,
      manifest::get(&data, key)?,
      &AssetFiles::of(document),
      &page,
   ))
}

fn validate(given: &Arguments) -> Outcome<u8> {
   let document = Document::open(Path::new(given.text("manifest")), ASSETS_SCHEMA)?;
   let page = text_encoder::default_page()?;
   let (problems, reports) = manifest::validate(&document.data(), &AssetFiles::of(&document), &page);
   let is_quiet = given.flag("quiet");

   for problem in &problems {
      println!("error: {problem}");
   }

   for (key, report) in &reports {
      match (&report.error, report.sprite()) {
         (Some(problem), _) => println!("error: {key}: {problem}"),
         _ if is_quiet => {}
         (None, Some(sprite)) => println!("ok: {key} ({} tiles)", sprite.tiles_total),
         (None, None) => println!("ok: {key}"),
      }
   }

   let bad = problems.len() + reports.values().filter(|report| !report.is_ok()).count();

   if !is_quiet {
      println!("{} assets, {bad} with problems", reports.len());
   }

   Ok(u8::from(bad > 0))
}
