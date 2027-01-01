//! The Doors tab: door animations with their cells, map entries, timing and sounds, played on a map that binds them.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::asset_keys::AssetKeys;
use super::desk::{Desk, LIST_WIDTH, Panel, choice_of, picture};
use super::playback::FrameClock;
use super::session::AssetSession;
use crate::assets::door_sounds::{self, KnownSounds};
use crate::assets::doors::{self, CLOSED_WORD, DOOR_KIND, EntryPlace, LOAD_END_WORD, MOVES, SHOWS, SLOTS};
use crate::assets::{AssetFiles, door_pictures};
use crate::compilers::assets::door::{CompiledDoor, DIRECTIONS, MAP_TILES, MAX_DOOR_CELLS, MAX_MAP_LAYERS};
use crate::compilers::assets::sprite::MAX_FRAME_DURATION;
use crate::compilers::manifest_paths::resolved;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind};
use crate::worlds::format::Cell;
use crate::worlds::{World, door_bindings};

/// Screen pixels per pixel of the preview.
const PREVIEW_ZOOM: usize = 4;

/// Width the preview starts with, in pixels.
const PREVIEW_WIDTH: i32 = 380;

/// What the choice of no world says.
/// What a sound that is not set shows.
const NO_SOUND: &str = "sound key (none)";

const ALONE: &str = "(the door alone)";

/// Farthest cell the preview can show, either way.
const MAX_CELL: i64 = 16383;

/// Display frames a step has when there is none to copy.
const NEW_TICKS: i64 = 4;

const SHEET: &str = "doors.sheet";
const WORLD: &str = "doors.world";

/// The Doors tab.
pub struct DoorsPanel {
   desk: Desk,
   keys: AssetKeys,
   /// The chosen door.
   door: Option<Json>,
   compiled: Option<CompiledDoor>,
   problem: Option<String>,
   sounds: Option<KnownSounds>,
   sound_problems: Vec<String>,
   /// The frame whose map entries are listed.
   entry_frame: i64,
   /// The step chosen in the lists of opening and closing.
   steps: [Option<usize>; 2],
   /// The worlds near the manifest, and those chosen besides.
   worlds: Vec<PathBuf>,
   world: Option<Rc<World>>,
   map: String,
   cell: Cell,
   /// The door and the world the cell was looked up for.
   located: Option<(Option<String>, Option<PathBuf>)>,
   /// Where the door stands, or what is wrong with the world.
   place: String,
   /// The frame shown: a number or the closed one.
   frame: String,
   clock: FrameClock,
   timeline: Vec<Json>,
}

/// A position among the moves and the name after the dot.
fn move_of(id: &str) -> Option<(usize, &str)> {
   let (which, part) = id.split_once('.')?;
   Some((MOVES.iter().position(|name| *name == which)?, part))
}

fn is_digits(text: &str) -> bool {
   !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The name a world has in the choice: its folder and file.
fn world_label(path: &Path) -> String {
   let name = |path: Option<&Path>| {
      path
         .and_then(Path::file_name)
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned()
   };
   format!("{}/{}", name(path.parent()), name(Some(path)))
}

impl DoorsPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         keys: AssetKeys::new(DOOR_KIND, "door", "door:NEW DOOR"),
         door: None,
         compiled: None,
         problem: None,
         sounds: None,
         sound_problems: Vec::new(),
         entry_frame: 0,
         steps: [None; 2],
         worlds: Vec::new(),
         world: None,
         map: String::new(),
         cell: Cell { x: 0, y: 0 },
         located: None,
         place: String::new(),
         frame: String::new(),
         clock: FrameClock::default(),
         timeline: Vec::new(),
      }
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn edit(&mut self, label: &str, change: impl FnOnce(&mut Json, &str, &AssetFiles) -> Outcome<()>) {
      if let Some(key) = self.keys.key.clone().filter(|_| self.door.is_some()) {
         self.desk.edit(label, |data, files| change(data, &key, files));
      }
   }

   /// Sets one of the door's fields, if it is another value.
   fn set(&mut self, name: &str, value: Json) {
      if self
         .door
         .as_ref()
         .is_some_and(|door| door.get(name) != Some(&value))
      {
         self.edit("Door", |data, key, files| {
            doors::set_fields(data, key, vec![(name, Some(value))], files)
         });
      }
   }

   fn set_sound(&mut self, which: &str, text: &str) {
      let Some(door) = &self.door else {
         return;
      };
      let old = door.get("sounds").cloned().unwrap_or_else(|| Json::object([]));
      let of = |name: &str| {
         let sound = if name == which {
            text.trim()
         } else {
            old.text(name).unwrap_or_default()
         };
         (!sound.is_empty()).then(|| sound.to_string())
      };
      let mut sounds = Json::object([]);

      for name in MOVES {
         if let Some(sound) = of(name) {
            sounds.set(name, sound);
         }
      }

      if sounds != old {
         self.set("sounds", sounds);
      }
   }

   fn edit_entry(&mut self, row: &str, slot: usize, text: &str) {
      let (Some(door), Ok(row)) = (&self.door, row.parse::<i64>()) else {
         return;
      };
      let layers = doors::layers_of(door).max(1);
      let place = EntryPlace {
         frame: self.entry_frame,
         cell: row / layers,
         layer: row % layers,
         slot: slot as i64,
      };

      match doors::parse_entry(text) {
         Ok(entry) => self.edit("Door entry", |data, key, files| {
            doors::set_entry(data, key, place, entry, files)
         }),
         Err(problem) => self.desk.say(problem.message()),
      }
   }

   fn put_steps(&mut self, which: usize, steps: &[(Json, i64)]) {
      self.edit("Door steps", |data, key, files| {
         doors::set_steps(data, key, MOVES[which], Some(steps), files)
      });
   }

   fn steps_of(&self, which: usize) -> Vec<(Json, i64)> {
      self
         .door
         .as_ref()
         .map(|door| doors::steps(door, MOVES[which]))
         .unwrap_or_default()
   }

   fn edit_step(&mut self, which: usize, row: usize, column: usize, text: &str) {
      let mut steps = self.steps_of(which);
      let text = text.trim();
      let is_frame = column == 0;
      let is_valid = is_digits(text) || (is_frame && text == CLOSED_WORD);
      let Some(step) = steps.get_mut(row) else {
         return;
      };

      match (text.parse::<i64>(), is_valid) {
         (Ok(number), true) if is_frame => step.0 = number.into(),
         (Ok(number), true) => step.1 = number,
         (Err(_), true) if is_frame && text == CLOSED_WORD => step.0 = CLOSED_WORD.into(),
         _ => {
            self.desk.say(format!(
               "The frame of a step is a number or {CLOSED_WORD}; its ticks a number"
            ));
            return;
         }
      }

      self.put_steps(which, &steps);
   }

   fn move_input(&mut self, which: usize, part: &str, input: &Input) {
      match (part, input) {
         ("steps", Input::EditCell(row, column, text)) => {
            if let Ok(row) = row.parse() {
               self.edit_step(which, row, *column, text);
            }
         }
         ("steps", _) => self.steps[which] = input.text().and_then(|row| row.parse().ok()),
         ("add", _) => {
            let mut steps = self.steps_of(which);
            let next = steps
               .last()
               .cloned()
               .unwrap_or_else(|| (CLOSED_WORD.into(), NEW_TICKS));
            steps.push(next);
            self.put_steps(which, &steps);
         }
         ("remove", _) => {
            let mut steps = self.steps_of(which);

            if let Some(row) = self.steps[which].filter(|&row| row < steps.len()) {
               steps.remove(row);
               self.put_steps(which, &steps);
            }
         }
         ("play", _) => {
            if let Some(door) = &self.door {
               self.timeline = doors::timeline(door, MOVES[which]);
               self.clock.start();
            }
         }
         _ => {}
      }
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   fn open_world(&mut self, path: Option<&Path>) {
      let Some(path) = path else {
         self.world = None;
         return;
      };
      let is_shown = |world: &Rc<World>| resolved(world.file().path()) == resolved(path);

      if !self.world.as_ref().is_some_and(is_shown) {
         // The game's own world shows what is not saved yet.
         let own = self.desk.session.game.world().filter(is_shown);
         let opened = own.map_or_else(|| World::open(path).map(Rc::new), Ok);

         match opened {
            Ok(world) => self.world = Some(world),
            Err(problem) => {
               self.world = None;
               self.place = format!("cannot open {}: {problem}", path.display());
            }
         }
      }

      let maps = self
         .world
         .as_ref()
         .map(|world| world.map_names())
         .unwrap_or_default();

      if !maps.contains(&self.map) {
         self.map = maps.first().cloned().unwrap_or_default();
      }
   }

   fn world_path(&self) -> Option<PathBuf> {
      Some(self.world.as_ref()?.file().path().to_path_buf())
   }

   /// Goes to the first cell that is bound to the door on any map, once per door and world.
   fn locate(&mut self) {
      let wanted = (self.keys.key.clone(), self.world_path());

      if self.located.as_ref() == Some(&wanted) {
         return;
      }

      self.located = Some(wanted);
      let (Some(world), Some(key)) = (&self.world, &self.keys.key) else {
         return;
      };
      let preferred = Some(self.map.as_str()).filter(|map| !map.is_empty());

      match door_bindings::anchor(world, key, preferred) {
         Some((map, found)) => {
            self.cell = found.cell;
            self.place = format!("{map} {},{}: {}", found.cell.x, found.cell.y, found.source);
            self.map = map;
         }
         None => {
            self.place = format!(
               "No map of this world binds {key} (World > Doors and draw order, or the door of a warp): pick a map \
                and a cell"
            );
         }
      }
   }

   /// Goes to the first cell of the chosen map that is bound to the door.
   fn find_cell(&mut self, is_quiet: bool) {
      let (Some(world), Some(key)) = (&self.world, &self.keys.key) else {
         return;
      };

      if self.map.is_empty() {
         return;
      }

      let bound = door_bindings::cells(world, &self.map, Some(key)).unwrap_or_else(|problem| {
         self.place = problem.message().to_string();
         Vec::new()
      });

      match bound.first() {
         Some(found) => {
            self.cell = found.cell;
            self.place = format!("{} {},{}: {}", self.map, found.cell.x, found.cell.y, found.source);
         }
         None if !is_quiet => self
            .desk
            .say(format!("No cell of {} is bound to {key}", self.map)),
         None => {}
      }
   }

   fn draw(&mut self, frame: Option<i64>) {
      let Some(door) = &self.compiled else {
         self.desk.show("preview", None, PREVIEW_ZOOM);
         return;
      };
      let on_map =
         self.world.as_ref().filter(|_| !self.map.is_empty()).map(|world| {
            door_pictures::on_map(world, &self.map, self.cell, door, frame, door_pictures::MARGIN)
         });
      let image = match on_map {
         Some(Ok(image)) => image,
         other => {
            if let Some(Err(problem)) = other {
               self.place = problem.message().to_string();
            }

            door_pictures::alone(door, frame, &door_pictures::gray_palettes(), None)
         }
      };
      self.desk.show("preview", Some(image), PREVIEW_ZOOM);
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn fields(&self) -> Vec<Element> {
      let plain_door = Json::object([]);
      let door = self.door.as_ref().unwrap_or(&plain_door);
      let is_there = self.door.is_some();
      let (w, h) = doors::cells_of(door);
      let show = doors::show_of(door);
      let is_tiles = show == SHOWS[0];
      let load = door.get("load_at").and_then(Json::as_text);
      let is_at_end = !door.has("load_at") || load == Some(LOAD_END_WORD);
      let load_at = self.compiled.as_ref().map_or(0, |door| door.load_at as i64);
      let sound = |which: &str| -> String {
         let sounds = door.get("sounds");
         let sound = sounds.and_then(|sounds| sounds.text(which));
         sound.unwrap_or_default().to_string()
      };
      let sheet = match door.get("sheet").filter(|_| is_tiles) {
         _ if !is_tiles => "(an override door has no sheet)".to_string(),
         sheet => match sheet.and_then(|sheet| sheet.text("image")) {
            Some(image) if !image.is_empty() => format!("{image} (indexed: pixels are map bank indices)"),
            _ => {
               let size = sheet.and_then(|sheet| sheet.list("size"));
               let side = |at: usize| size.and_then(|size| size.get(at)).map_or("?".to_string(), plain);
               format!("shapes, {}x{}", side(0), side(1))
            }
         },
      };
      let sound_tip = "sound:NAME: a sound asset of the manifest or a constant of the game's scripts (the sound ids \
                       `sound se NAME` plays); the studio checks it, the engine does not yet";
      let row = |id: &str, elements: Vec<Element>| Element::group(Kind::Row, id, elements);
      let mut fields = vec![
         row(
            "cells_row",
            vec![
               Element::number("cells_w", "Cells", w, 1, MAX_DOOR_CELLS).when(is_there),
               Element::number("cells_h", "x", h, 1, MAX_DOOR_CELLS).when(is_there),
               Element::text("cells_note", "cells (the anchor is the bottom-left one)"),
            ],
         ),
         Element::number(
            "layers",
            "Map layers",
            doors::layers_of(door),
            1,
            MAX_MAP_LAYERS,
         )
         .when(is_there),
         choice_of("show", "Frames show as", &show, SHOWS)
            .with_tip(
               "tiles: the frames' tiles load into the map's tile area and the entries draw them; override: each \
                frame is the cells' own map entries",
            )
            .when(is_there),
         row(
            "sheet_row",
            vec![
               Element::text("sheet", format!("Sheet: {sheet}")).growing(),
               Element::button(
                  "choose_sheet",
                  "Indexed sheet...",
                  "A palette PNG of the frames, one after another in reading order; its pixels are indices into the \
                   map bank each entry names",
               )
               .when(is_there),
            ],
         ),
         Element::number(
            "frame_tiles",
            "Tiles per frame",
            door
               .integer("frame_tiles")
               .filter(|_| is_tiles)
               .unwrap_or(1),
            1,
            MAP_TILES,
         )
         .when(is_there && is_tiles),
         row(
            "load_row",
            vec![
               Element::check(
                  "load_end",
                  "Loaded at the end of the map's tile area",
                  is_at_end,
               )
               .when(is_there && is_tiles),
               Element::number("load_at", "or at", load_at, 0, MAP_TILES - 1)
                  .when(is_there && is_tiles && !is_at_end),
            ],
         ),
         choice_of(
            "exit",
            "Exit",
            door.text("exit").unwrap_or(DIRECTIONS[0]),
            DIRECTIONS,
         )
         .with_tip("The direction a walker arriving on the door walks out")
         .when(is_there),
         Element::line("sound_open", "Open sound", sound(MOVES[0]))
.with_hint(NO_SOUND)
            .with_tip(sound_tip)
            .when(is_there),
         Element::line("sound_close", "Close sound", sound(MOVES[1]))
.with_hint(NO_SOUND)
            .with_tip(sound_tip)
            .when(is_there),
      ];

      if let Some(problem) = &self.problem {
         fields.push(Element::problem("problem", problem));
      }

      if !self.sound_problems.is_empty() {
         fields.push(Element::problem("sound_problems", self.sound_problems.join("\n")));
      }

      fields
   }

   fn entries(&self) -> Vec<Element> {
      let Some(door) = &self.door else {
         return Vec::new();
      };
      let (w, h) = doors::cells_of(door);
      let layers = doors::layers_of(door);
      let mut rows = Vec::new();

      for cell in 0..w * h {
         for layer in 0..layers {
            let mut cells = vec![format!("cell {cell} ({},{}) layer {layer}", cell % w, cell / w)];
            cells.extend((0..SLOTS.len() as i64).map(|slot| {
               let place = EntryPlace {
                  frame: self.entry_frame,
                  cell,
                  layer,
                  slot,
               };
               doors::entry(door, place)
                  .and_then(doors::entry_text)
                  .unwrap_or_else(|_| "?".to_string())
            }));
            rows.push(Row::new(rows.len().to_string(), cells));
         }
      }

      let columns = std::iter::once(("Cell", CellForm::Text)).chain(SLOTS.map(|slot| (slot, CellForm::Edit)));
      let table = Element::table("entries", "", columns, rows)
         .with_tip("tK: frame tile K; pB: palette bank B; h / v / hv: flipped; or a raw map entry (0x...)");
      let mut heading = vec![Element::text(
         "entries_heading",
         "Entries per cell (top row first) and layer",
      )];

      if doors::show_of(door) != SHOWS[0] {
         let last = self.last_frame();
         heading.push(Element::number("entry_frame", "Frame", self.entry_frame, 0, last));
      }

      vec![Element::group(Kind::Row, "entries_row", heading), table.growing()]
   }

   fn last_frame(&self) -> i64 {
      let frames = self.compiled.as_ref().map_or(1, |door| door.frame_count);
      (frames as i64 - 1).max(0)
   }

   fn timing(&self, which: usize) -> Element {
      let id = |part: &str| format!("{}.{part}", MOVES[which]);
      let is_reverse = self.door.as_ref().is_some_and(doors::is_reverse);
      let is_open = which == 0;
      let steps = self.steps_of(which);
      let rows = steps
         .iter()
         .enumerate()
         .map(|(row, (frame, ticks))| Row::new(row.to_string(), [plain(frame), ticks.to_string()]));
      let chosen = self.steps[which].map(|row| row.to_string()).unwrap_or_default();
      let columns = [("Frame", CellForm::Edit), ("Ticks", CellForm::Edit)];
      let tip = format!(
         "Frame: a frame number or \"closed\"; ticks: display frames it shows (1-{MAX_FRAME_DURATION}); the frame of \
          a step is drawn on its first display frame"
      );
      let mut elements = vec![
         Element::text(id("heading"), if is_open { "Open" } else { "Close" }),
         Element::table(id("steps"), chosen, columns, rows.collect())
            .with_tip(tip)
            .when(self.door.is_some() && (is_open || !is_reverse))
            .growing(),
         Element::group(
            Kind::Row,
            id("buttons"),
            vec![
               Element::button(id("add"), "Add step", ""),
               Element::button(id("remove"), "Remove step", ""),
               Element::button(id("play"), "Play", "Play it at the GBA's frame rate"),
            ],
         ),
      ];

      if !is_open {
         elements.push(Element::check(
            "reverse",
            "Close: the open steps reversed",
            is_reverse,
         ));
      }

      Element::group(Kind::Column, id("pane"), elements).growing()
   }

   fn preview(&self) -> Element {
      let world = self
         .world_path()
         .map(|path| path.to_string_lossy().into_owned())
         .unwrap_or_default();
      let worlds = self
         .worlds
         .iter()
         .map(|path| (path.to_string_lossy().into_owned(), world_label(path)));
      let worlds = std::iter::once((String::new(), ALONE.to_string())).chain(worlds);
      let maps = self
         .world
         .as_ref()
         .map(|world| world.map_names())
         .unwrap_or_default();
      let frames = std::iter::once(CLOSED_WORD.to_string())
         .chain((0..=self.last_frame()).map(|frame| frame.to_string()));
      let row = |id: &str, elements: Vec<Element>| Element::group(Kind::Row, id, elements);
      Element::group(
         Kind::Scroll,
         "preview_pane",
         vec![
            row(
               "world_row",
               vec![
                  Element::choice("world", "World", world, worlds).growing(),
                  Element::button("browse", "...", "Preview on another world's map"),
               ],
            ),
            choice_of("map", "Map", &self.map, maps),
            row(
               "cell_row",
               vec![
                  Element::number("cell_x", "Anchor cell", self.cell.x.into(), -MAX_CELL, MAX_CELL),
                  Element::number("cell_y", "", self.cell.y.into(), -MAX_CELL, MAX_CELL),
                  Element::button(
                     "bound_cell",
                     "Bound cell",
                     "The map's first cell bound to this door (a warp's door, or a bound metatile)",
                  ),
               ],
            ),
            choice_of("frame", "Frame", &self.frame, frames),
            picture("preview"),
            Element::text("place", &self.place),
         ],
      )
   }
}

impl Panel for DoorsPanel {
   fn id(&self) -> &'static str {
      "doors"
   }

   fn title(&self) -> &'static str {
      "Doors"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn shown(&mut self) {
      let mut worlds = door_sounds::worlds_near(&self.desk.session.document);

      if let Some(path) = self.world_path().filter(|path| !worlds.contains(path)) {
         worlds.push(path);
      }

      if self.world.is_none()
         && self.located.is_none()
         && let Some(path) = worlds.first().cloned()
      {
         self.open_world(Some(&path));
      }

      self.worlds = worlds;
      self.refresh();
   }

   fn refresh(&mut self) {
      self.keys.refresh(&self.desk);
      self.door = self.keys.asset(&self.desk);
      let session = Rc::clone(&self.desk.session);
      let compiled = self
         .door
         .as_ref()
         .map(|door| doors::compiled(&session.document.data(), door, &session.files()));
      let (compiled, problem) = match compiled {
         Some(Ok(door)) => (Some(door), None),
         Some(Err(problem)) => (None, Some(problem.message().to_string())),
         None => (None, None),
      };
      self.compiled = compiled;
      self.problem = problem;
      let door = self.door.as_ref().filter(|door| door.has("sounds"));
      self.sounds = door.map(|_| door_sounds::known_sounds(&session.document));
      self.sound_problems = match (door, &self.sounds) {
         (Some(door), Some(known)) => door_sounds::problems(door, known),
         _ => Vec::new(),
      };
      let last = self.last_frame();
      self.entry_frame = self.entry_frame.clamp(0, last);

      if self.frame.is_empty() {
         self.frame = last.to_string();
      } else if self.frame.parse::<i64>().is_ok_and(|frame| frame > last) {
         self.frame = CLOSED_WORD.to_string();
      }

      self.locate();
      self.draw(self.frame.parse().ok());
   }

   fn form(&self) -> Element {
      let mut middle = self.fields();
      middle.extend(self.entries());
      middle.push(Element::group(
         Kind::Row,
         "timing",
         vec![self.timing(0), self.timing(1)],
      ));
      Element::group(
         Kind::Split,
         "doors_page",
         vec![
            self
               .keys
               .form(
                  &self.desk,
                  "Doors",
                  "A door that compiles: an empty sheet of frames",
               )
               .wide(LIST_WIDTH),
            Element::group(Kind::Scroll, "door_pane", middle).growing(),
            self.preview().wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let before = self.keys.key.clone();

      if self.keys.input(&mut self.desk, id, &input) {
         if self.keys.key != before {
            self.frame.clear();
         }

         return;
      }

      if let Some((which, part)) = move_of(id) {
         self.move_input(which, part, &input);
         return;
      }

      let number = input.number();
      let text = input.text().unwrap_or_default().to_string();

      match (id, number) {
         ("cells_w" | "cells_h", Some(number)) => {
            let old = self.door.as_ref().map(doors::cells_of).unwrap_or_default();
            let size = if id == "cells_w" {
               (number, old.1)
            } else {
               (old.0, number)
            };

            if size != old {
               self.edit("Door cells", |data, key, files| {
                  doors::set_cells(data, key, size, files)
               });
            }
         }
         ("layers", Some(layers)) => {
            if self.door.as_ref().map(doors::layers_of) != Some(layers) {
               self.edit("Door layers", |data, key, files| {
                  doors::set_layers(data, key, layers, files)
               });
            }
         }
         ("show", _) => self.edit("Door frames", |data, key, files| {
            doors::set_show(data, key, &text, files)
         }),
         ("exit", _) => self.set("exit", text.into()),
         ("frame_tiles", Some(tiles)) => self.set("frame_tiles", tiles.into()),
         ("load_end", _) if input.flag() => self.set("load_at", LOAD_END_WORD.into()),
         ("load_end", _) => {
            let place = self.compiled.as_ref().map_or(0, |door| door.load_at as i64);
            self.set("load_at", place.into());
         }
         ("load_at", Some(place)) => self.set("load_at", place.into()),
         ("sound_open", _) => self.set_sound(MOVES[0], &text),
         ("sound_close", _) => self.set_sound(MOVES[1], &text),
         ("choose_sheet", _) if self.door.is_some() => {
            let ask = Ask::path(SHEET, AskKind::OpenFile, "Indexed door sheet", &["*.png"]);
            self.desk.ask(ask);
         }
         ("entries", _) => {
            if let Input::EditCell(row, column, text) = &input {
               self.edit_entry(row, column.saturating_sub(1), text);
            }
         }
         ("entry_frame", Some(frame)) => self.entry_frame = frame,
         ("reverse", _) => {
            let steps = (!input.flag()).then(|| self.steps_of(1));
            self.edit("Door close", |data, key, files| {
               doors::set_steps(data, key, MOVES[1], steps.as_deref(), files)
            });
         }
         ("world", _) => self.open_world((!text.is_empty()).then_some(Path::new(&text))),
         ("browse", _) => {
            let ask = Ask::path(
               WORLD,
               AskKind::OpenFile,
               "Preview on a world",
               &["world.json", "*.json"],
            );
            self.desk.ask(ask);
         }
         ("map", _) => {
            self.map = text;
            self.find_cell(true);
         }
         ("cell_x", Some(x)) => self.cell.x = x.clamp(-MAX_CELL, MAX_CELL) as i32,
         ("cell_y", Some(y)) => self.cell.y = y.clamp(-MAX_CELL, MAX_CELL) as i32,
         ("bound_cell", _) => self.find_cell(false),
         ("frame", _) => self.frame = text,
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let is_for_keys = self.keys.answer(&mut self.desk, id, answer, |data, files, key| {
         doors::new_door(data, key, (1, 1), SHOWS[0], None, files)
      });
      let path = answer.name("path").map(PathBuf::from);

      match (id, path) {
         _ if is_for_keys => self.frame.clear(),
         (SHEET, Some(path)) => self.edit("Door sheet", |data, key, files| {
            doors::set_sheet_image(data, key, &path, files).map(drop)
         }),
         (WORLD, Some(path)) => {
            self.open_world(Some(&path));

            if let Some(path) = self.world_path().filter(|path| !self.worlds.contains(path)) {
               self.worlds.push(path);
            }
         }
         _ => {}
      }
   }

   fn is_moving(&self) -> bool {
      self.clock.is_running()
   }

   fn tick(&mut self, now: u64) {
      if !self.clock.is_running() {
         return;
      }

      let mut at = self.clock.frame(now);

      if at >= self.timeline.len() {
         self.clock.stop();
         at = self.timeline.len().saturating_sub(1);
      }

      if let Some(frame) = self.timeline.get(at) {
         self.draw(frame.as_integer());
      }
   }

   fn hidden(&mut self) {
      self.clock.stop();
   }
}
