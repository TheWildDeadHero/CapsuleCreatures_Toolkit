//! Drives a page of a game from standard input, for comparisons with the Python editor's windows: one JSON command a
//! line, one JSON answer a line. `drive_page PROJECT.json PAGE`.
//!
//! - `{"form": ""}`: every element shown; `{"form": ID}`: the elements from one on.
//! - `{"id": ID, "press": true}`, `"value": TEXT`, `"edit": [ROW, COLUMN, TEXT]`, `"tick": [ROW, BOOL]`,
//!   `"activate": ROW`, `"open": [ROW, BOOL]`, `"drop": [ROW, ONTO]`, `"beside": [ROW, OTHER, "above" | "below"]`.
//! - `{"menu": ID, "row": ROW}`, and with `"choose": ENTRY` runs an entry of it.
//! - `{"answer": {ID: VALUE}}`, `{"answer": null}` (cancel): answers the question asked now.
//! - `{"pointer": ID, "at": [[X, Y], ...], "button": "right"}`: presses a button on a canvas, drags it over the places
//!   and lets it go; `"button": ""` only moves there. `{"pointer": ID, "key": "Ctrl+C"}`: a key with the canvas in focus.
//! - `{"command": ID}`: runs an entry of the page's menus; `{"cursor": [ID, PLACE]}`: the text cursor went there.
//! - `{"undo": 1}`, `{"redo": 1}`, `{"save": 1}`, `{"wait": 1}` (until nothing moves).
//!
//! Each answer holds the `status` line and the question `ask`, if there is one.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Duration;

use studio_core::json::{self, Json};
use studio_core::studio::{
   Answer, Ask, Button, Canvas, Element, Input, MenuItem, Pointer, Row, Side, StudioWindow,
};

/// Milliseconds between two looks at the clock.
const FRAME: u64 = 16;

/// Width of the view a canvas is laid out in, pixels.
const VIEW_WIDTH: f64 = 400.0;

/// Most looks at the clock while something moves.
const LOOKS: usize = 20_000;

fn texts(values: &[String]) -> Json {
   Json::array(values.iter().map(String::as_str))
}

fn row_json(row: &Row) -> Json {
   let tips = row
      .cell_tips
      .iter()
      .map(|(column, tip)| Json::array([Json::from(*column), tip.as_str().into()]));
   let forms = row
      .forms
      .iter()
      .map(|(column, form)| Json::array([Json::from(*column), format!("{form:?}").into()]));
   let shades = row
      .shades
      .iter()
      .map(|(column, paint)| Json::array([Json::from(*column), format!("{paint:?}").into()]));
   let tones = row
      .cell_tones
      .iter()
      .map(|(column, tone)| Json::array([Json::from(*column), format!("{tone:?}").into()]));
   Json::object([
      ("key", row.key.as_str().into()),
      ("cells", texts(&row.cells)),
      ("depth", row.depth.into()),
      ("tip", row.tip.as_str().into()),
      ("tone", format!("{:?}", row.tone).into()),
      ("checked", row.checked.into()),
      ("tips", Json::array(tips)),
      ("forms", Json::array(forms)),
      ("shades", Json::array(shades)),
      ("tones", Json::array(tones)),
   ])
}

fn element_json(element: &Element) -> Json {
   let labels: Vec<String> = element
      .choices
      .iter()
      .map(|choice| choice.label.clone())
      .collect();
   let keys: Vec<String> = element.choices.iter().map(|choice| choice.key.clone()).collect();
   Json::object([
      ("id", element.id.as_str().into()),
      ("kind", format!("{:?}", element.kind).into()),
      ("label", element.label.as_str().into()),
      ("tip", element.tip.as_str().into()),
      ("enabled", element.enabled.into()),
      ("value", element.value.as_str().into()),
      ("hint", element.hint.as_str().into()),
      ("is_default", element.is_default.into()),
      ("lowest_text", element.lowest_text.as_str().into()),
      ("unit", element.unit.as_str().into()),
      ("range", Json::array([element.lowest, element.highest])),
      ("choices", texts(&labels)),
      ("keys", texts(&keys)),
      ("columns", texts(&element.columns)),
      ("column_tips", texts(&element.column_tips)),
      (
         "reveal",
         Json::array([element.reveal.line, element.reveal.column]),
      ),
      ("rows", Json::array(element.rows.iter().map(row_json))),
      ("children", Json::array(element.children.iter().map(element_json))),
   ])
}

fn ask_json(ask: &Ask) -> Json {
   Json::object([
      ("id", ask.id.as_str().into()),
      ("title", ask.title.as_str().into()),
      ("accept", ask.accept.as_str().into()),
      ("other", ask.other.as_str().into()),
      ("elements", Json::array(ask.elements.iter().map(element_json))),
   ])
}

fn menu_json(items: &[MenuItem]) -> Json {
   Json::array(items.iter().map(|item| {
      Json::object([
         ("id", item.id.as_str().into()),
         ("label", item.label.as_str().into()),
         ("enabled", item.enabled.into()),
         ("items", menu_json(&item.items)),
      ])
   }))
}

/// What a command does with an element.
fn input_of(command: &Json) -> Option<Input> {
   let part = |key: &str, at: usize| {
      let part = command.list(key)?.get(at)?;
      part.as_text().map(str::to_string)
   };
   let flag = |key: &str| command.list(key)?.get(1).map(|flag| flag.as_bool() == Some(true));

   if command.has("press") {
      Some(Input::Press)
   } else if let Some(text) = command.text("value") {
      Some(Input::Value(text.to_string()))
   } else if let Some(row) = command.text("activate") {
      Some(Input::ActivateRow(row.to_string()))
   } else if let Some(row) = part("edit", 0) {
      let column = command.list("edit")?.get(1)?.as_integer()?;
      Some(Input::EditCell(
         row,
         usize::try_from(column).ok()?,
         part("edit", 2)?,
      ))
   } else if let Some(row) = part("tick", 0) {
      Some(Input::CheckRow(row, flag("tick")?))
   } else if let Some(row) = part("open", 0) {
      Some(Input::OpenRow(row, flag("open")?))
   } else if let Some(row) = part("drop", 0) {
      Some(Input::DropRow(row, part("drop", 1)?))
   } else {
      let side = if part("beside", 2)? == "above" {
         Side::Above
      } else {
         Side::Below
      };
      Some(Input::DropBeside(part("beside", 0)?, part("beside", 1)?, side))
   }
}

/// Does with a canvas what a command says. Tells whether it could.
fn point(canvas: &mut dyn Canvas, command: &Json) -> bool {
   canvas.size(VIEW_WIDTH);

   if let Some(key) = command.text("key") {
      return canvas.key(key);
   }

   // A pixel is enough for what is pressed here.
   let number = |value: Option<&Json>| value?.as_integer().map(|pixel| pixel as f64);
   let place = |at: &Json| {
      let at = at.as_array()?;
      Some((number(at.first())?, number(at.get(1))?))
   };
   let places: Vec<(f64, f64)> = command
      .list("at")
      .into_iter()
      .flatten()
      .filter_map(place)
      .collect();
   let button = match command.text("button") {
      None => Some(Button::Left),
      Some("right") => Some(Button::Right),
      Some(_) => None,
   };
   let Some((x, y)) = places.first() else {
      return false;
   };
   canvas.pointer(Pointer::Move(*x, *y));

   if let Some(button) = button {
      canvas.pointer(Pointer::Press(button, *x, *y));
      places[1..]
         .iter()
         .for_each(|(x, y)| canvas.pointer(Pointer::Move(*x, *y)));
      canvas.pointer(Pointer::Release);
   }

   true
}

struct Driver {
   window: StudioWindow,
   ask: Option<Ask>,
   now: u64,
}

impl Driver {
   fn form(&self, id: &str) -> Json {
      let form = self.window.page().map(|page| page.form());
      let shown = form
         .as_ref()
         .and_then(|form| if id.is_empty() { Some(form) } else { form.find(id) });
      shown.map(element_json).into()
   }

   fn answer(&mut self, values: &Json) {
      let Some(ask) = self.ask.take() else {
         return;
      };
      let answer = match values.as_object() {
         None => Answer::Cancel,
         Some(given) => {
            let mut all = BTreeMap::new();
            ask.elements
               .iter()
               .for_each(|element| collect_values(element, &mut all));
            let text = |value: &Json| value.as_text().map_or_else(|| json::plain(value), str::to_string);
            all.extend(given.iter().map(|(id, value)| (id.to_string(), text(value))));
            Answer::Accept(all)
         }
      };
      self.window.answer(&ask.id, &answer);
   }

   fn wait(&mut self) {
      for _ in 0..LOOKS {
         self.now += FRAME;
         self.window.tick(self.now);

         if !self.window.is_moving() {
            return;
         }

         std::thread::sleep(Duration::from_millis(1));
      }
   }

   fn run(&mut self, command: &Json) -> Json {
      let mut result = Json::Null;
      let row = command.text("row").map(str::to_string);

      if let Some(id) = command.text("form") {
         result = self.form(id);
      } else if let Some(values) = command.get("answer") {
         self.answer(values);
      } else if command.has("wait") {
         self.wait();
      } else if command.has("save") {
         result = self.window.save().into();
      } else if let Some(id) = command.text("command") {
         self.window.command(id);
      } else if let Some(page) = self.window.page_mut() {
         if let Some(id) = command.text("menu") {
            match command.text("choose") {
               Some(entry) => page.menu_chosen(id, row.as_deref(), entry),
               None => result = menu_json(&page.row_menu(id, row.as_deref())),
            }
         } else if let Some([id, place]) = command.list("cursor").map(Vec::as_slice) {
            let place = place.as_integer().and_then(|place| usize::try_from(place).ok());
            page.cursor_moved(id.as_text().unwrap_or_default(), place.unwrap_or_default());
         } else if let Some(id) = command.text("pointer") {
            result = page
               .canvas(id)
               .is_some_and(|canvas| point(canvas, command))
               .into();
         } else if command.has("undo") {
            page.undo();
         } else if command.has("redo") {
            page.redo();
         } else if let (Some(id), Some(input)) = (command.text("id"), input_of(command)) {
            page.input(id, input);
         } else {
            result = "no such command".into();
         }
      }

      if let Some(ask) = self.window.take_ask() {
         self.ask = Some(ask);
      }

      Json::object([
         ("result", result),
         ("status", self.window.status().into()),
         ("ask", self.ask.as_ref().map(ask_json).into()),
      ])
   }
}

fn collect_values(element: &Element, values: &mut BTreeMap<String, String>) {
   values.insert(element.id.clone(), element.value.clone());
   element
      .children
      .iter()
      .for_each(|child| collect_values(child, values));
}

fn main() {
   let arguments: Vec<String> = std::env::args().collect();
   let [_, project, page] = arguments.as_slice() else {
      eprintln!("use: drive_page PROJECT.json PAGE");
      std::process::exit(2);
   };
   let mut window = StudioWindow::new();
   window.open(Path::new(project));
   let at = window.pages().iter().position(|shown| shown.id() == page);

   let Some(at) = at else {
      eprintln!("no page {page}: {}", window.status());
      std::process::exit(1);
   };
   window.show_page(at);
   let mut driver = Driver {
      window,
      ask: None,
      now: 0,
   };

   for line in std::io::stdin().lock().lines().map_while(Result::ok) {
      let answer = match json::parse(&line) {
         Ok(command) => driver.run(&command),
         Err(problem) => problem.message().into(),
      };
      println!("{}", json::format_flat(&answer));
      let _ = std::io::stdout().flush();
   }
}
