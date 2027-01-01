//! Runs the map editor's actions from JSON: {"action": NAME, ...}. Each one is what a click in the editor does, so a
//! script and a user get the same files.

use studio_core::editing::{MapSession, MapTool};
use studio_core::json::{Json, repr_text};
use studio_core::worlds::{AttributeField, Cell, Stamp};
use studio_core::{Outcome, StudioError, refuse};

/// Runs one action.
pub fn run(session: &mut MapSession, action: &Json) -> Outcome<()> {
   let number = |key: &str| action.integer(key).unwrap_or(0);
   let layer = action
      .integer("layer")
      .and_then(|layer| usize::try_from(layer).ok());

   match text(action, "action")? {
      "apply" => {
         session.select_layer(layer);
         session.select_tool(tool(action)?);

         if let Some(rows) = action.list("stamp") {
            let names = |row: &Json| row.as_array().into_iter().flatten().map(name_of).collect();
            session.select_stamp(Stamp::new(rows.iter().map(names).collect())?);
         }

         if let Some(name) = action.text("field") {
            let Some(field) = AttributeField::named(name) else {
               refuse!("no attribute {}", repr_text(name));
            };
            session.select_field(field);
            session.select_value(number("value"));
            session.select_behavior(action.text("behavior"));
         }

         session.apply(&cells(action)?);
      }
      "paint_border" => {
         session.select_layer(Some(layer.unwrap_or(0)));
         session.select_tool(tool(action)?);
         session.paint_border(&cells(action)?);
      }
      "resize_border" => {
         session.resize_border(action.integer("w").unwrap_or(1), action.integer("h").unwrap_or(1));
      }
      "add_layer" => session.add_layer(number("bg")),
      "remove_layer" => {
         session.select_layer(Some(layer.unwrap_or(0)));
         session.remove_layer();
      }
      "set_layer" => {
         session.select_layer(Some(layer.unwrap_or(0)));
         session.set_layer(number("bg"), number("priority"), text(action, "purpose")?);
      }
      "set_tilesets" => {
         let tilesets: Vec<String> = action.entries("tilesets").iter().filter_map(name_of).collect();
         session.set_tilesets(&tilesets);
      }
      "set_uses_all" => session.set_uses_all(action.get("all").and_then(Json::as_bool) == Some(true)),
      "set_backdrop" => session.set_backdrop(text(action, "color")?),
      "trim" => session.trim(),
      "undo" => session.undo(),
      "redo" => session.redo(),
      unknown => refuse!("unknown action {}", repr_text(unknown)),
   }

   Ok(())
}

fn name_of(value: &Json) -> Option<String> {
   value.as_text().map(str::to_string)
}

fn tool(action: &Json) -> Outcome<MapTool> {
   let name = text(action, "tool")?;
   MapTool::named(name).ok_or_else(|| StudioError::new(format!("no tool {}", repr_text(name))))
}

fn text<'a>(action: &'a Json, key: &str) -> Outcome<&'a str> {
   let name = action.text("action").unwrap_or("an action");
   action
      .text(key)
      .ok_or_else(|| StudioError::new(format!("{name} needs {}", repr_text(key))))
}

fn cells(action: &Json) -> Outcome<Vec<Cell>> {
   let cell = |value: &Json| match value.as_array().map(Vec::as_slice) {
      Some([Json::Integer(x), Json::Integer(y)]) => Ok(Cell::new(*x as i32, *y as i32)),
      _ => Err(StudioError::new("cells are [x, y]")),
   };
   action.entries("cells").iter().map(cell).collect()
}
