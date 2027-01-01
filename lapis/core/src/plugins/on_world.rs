//! What plugins do with an open world: their checks of it, and their tools, overlays and texts for the map editor.

use std::cell::RefCell;
use std::path::Path;

use super::connectors::loading::sources_of;
use super::python::{self, Failure};
use super::registry::{MapTool, Registry, cell_of, texts};
use crate::documents::group;
use crate::error::Outcome;
use crate::json::Json;
use crate::worlds::{Cell, Diagnostic, World};

/// A color with its opacity.
pub type Color = [u8; 4];

/// What an overlay shows on a cell.
#[derive(Clone, Debug)]
pub struct OverlayCell {
   /// The cell.
   pub at: Cell,
   /// Its color.
   pub color: Option<Color>,
   /// A short text.
   pub text: Option<String>,
}

thread_local! {
   /// Which Python side knows a world, and the world's state there.
   static KNOWN: RefCell<Option<(u64, String)>> = const { RefCell::new(None) };
}

fn or_null<T: Into<Json>>(value: Option<T>) -> Json {
   value.map_or(Json::Null, T::into)
}

impl Registry {
   /// Asks about a world. Its unsaved changes are only told when something changed since the last question.
   fn ask_about(
      &self,
      call: &str,
      world: &World,
      map: Option<&str>,
      given: &[(&str, Json)],
   ) -> Result<Json, Failure> {
      let file = world.file().path().display().to_string();
      let state = world.revisions();
      let question = self
         .question(&[("world", file.into()), ("map", or_null(map))])
         .with(given);
      let is_known = KNOWN.with_borrow(|known| {
         let known = known.as_ref().filter(|(_, own)| *own == state);
         known.is_some_and(|(start, _)| Some(*start) == python::current())
      });
      let question = if is_known {
         question
      } else {
         question.with(&[("sources", sources_of(&world.documents()))])
      };
      KNOWN.set(None);
      let answer = python::ask(call, question)?;
      KNOWN.set(python::current().map(|start| (start, state)));
      Ok(answer)
   }

   /// The plugins' findings in a world.
   pub fn validate(&self, world: &World, map: Option<&str>) -> Vec<Diagnostic> {
      if !self.has_validators {
         return Vec::new();
      }

      Self::findings_of(self.ask_about("validate", world, map, &[]))
   }

   /// What an overlay shows on cells, each given with its attributes.
   pub fn overlay(
      &self,
      world: &World,
      map: &str,
      overlay: &str,
      cells: &[(Cell, i64)],
   ) -> Outcome<Vec<OverlayCell>> {
      let cells = cells
         .iter()
         .map(|(at, cell)| Json::Array(vec![at.x.into(), at.y.into(), (*cell).into()]));
      let given = [
         ("overlay", overlay.into()),
         ("cells", Json::Array(cells.collect())),
      ];
      let answer = self
         .ask_about("overlay", world, Some(map), &given)
         .map_err(Failure::problem)?;
      let shown = answer.as_array().into_iter().flatten().filter_map(|own| {
         let [x, y, color, text] = own.as_array()?.as_slice() else {
            return None;
         };
         let parts = color.as_array().into_iter().flatten();
         let parts: Vec<u8> = parts
            .filter_map(|part| u8::try_from(part.as_integer()?).ok())
            .collect();
         Some(OverlayCell {
            at: cell_of(Some(&Json::Array(vec![x.clone(), y.clone()])))?,
            color: Color::try_from(parts).ok(),
            text: text.as_text().filter(|text| !text.is_empty()).map(str::to_string),
         })
      });
      Ok(shown.collect())
   }

   /// The plugins' texts about a cell with its attributes.
   pub fn hover_texts(&self, world: &World, map: &str, at: Cell, cell: i64) -> Vec<String> {
      if !self.has_hover_texts {
         return Vec::new();
      }

      let given = [("x", at.x.into()), ("y", at.y.into()), ("cell", cell.into())];

      match self.ask_about("hover", world, Some(map), &given) {
         Ok(answer) => {
            let texts = answer.as_array().into_iter().flatten().filter_map(Json::as_text);
            texts.map(str::to_string).collect()
         }
         Err(failure) => vec![format!("({})", failure.problem())],
      }
   }

   /// Applies a map tool to cells, as one undo step. Gives its status lines.
   pub fn use_tool(&self, world: &World, map: &str, tool: &MapTool, cells: &[Cell]) -> Outcome<Vec<String>> {
      let cells = cells.iter().map(|at| Json::array([at.x, at.y]));
      let question = self.question(&[
         ("world", world.file().path().display().to_string().into()),
         ("map", map.into()),
         ("sources", sources_of(&world.documents())),
         ("tool", tool.id.as_str().into()),
         ("cells", Json::Array(cells.collect())),
      ]);
      let answer = python::ask("tool", question).map_err(Failure::problem)?;
      group(|| {
         for own in answer.entries("changed") {
            let own = own.as_array().map_or(&[][..], Vec::as_slice);
            let [Json::Text(path), Json::Text(schema), data, Json::Text(label)] = own else {
               continue;
            };
            let document = world.open_file(Path::new(path), schema)?;
            document.edit(label, |own| {
               *own = data.clone();
               Ok(())
            })?;
         }

         Ok(())
      })?;
      Ok(texts(&answer, "status"))
   }
}
