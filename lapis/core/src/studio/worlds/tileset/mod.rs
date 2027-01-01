//! The Tileset tab: a tileset's sheets, the metatiles made of their tiles, where a fixed tileset loads, and tile
//! animations.

mod animations;
mod bank_view;
mod edits;
mod list_view;
mod maker_view;
mod pictures;
mod placement;
mod sheet_view;
mod target_view;

use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, buttons};
use crate::compilers::PixelImage;
use crate::documents::DocumentRef;
use crate::json::Json;
use crate::studio::GameRef;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::worlds::format::MAX_PALETTES;
use crate::worlds::tilesets::{self, TileName};
use crate::worlds::{World, tileset_place};
use bank_view::BankView;
use list_view::ListView;
use maker_view::MakerView;
use pictures::{Pictures, shown_bank};
use sheet_view::{Picked, SheetDeed, SheetView};
use target_view::TargetView;

/// Width the metatiles' pane starts with, pixels.
const METATILES_WIDTH: i32 = 380;

/// Screen pixels per pixel of the small picture of the metatile.
const PREVIEW_ZOOM: f64 = 2.0;

/// Screen pixels per pixel of the picture beside the pointer that carries tiles.
const CARRY_ZOOM: usize = 3;

const PICK_NOTE: &str = "Pick tiles (click, or drag across up to 2x2), then drag them onto the metatile.";
const MAKER_NOTE: &str = "Drag tiles from the sheet onto the metatile (or onto the list above for a new one). Click \
                          stamps the picked tiles, right click clears, H / V mirror the tile under the mouse.";
const GRAPHICS_NOTE: &str = "Metatiles are graphics only. Behavior, collision, elevation, encounters and environment \
                             tags are painted on the map's attribute layer (Map tab).";
const SHEET_TIP: &str = "Click a tile, or drag across up to 2x2 tiles, then drag them out onto the metatile";
const MAKER_TIP: &str = "Drag tiles here from the sheet, or click to stamp the picked tiles. Right click clears a \
                         tile; H / V mirror the tile under the mouse.";

/// The tab's canvases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
   Sheet,
   Maker,
   Preview,
   List,
   Banks,
   Targets,
}

impl View {
   const ALL: [Self; 6] = [
      Self::Sheet,
      Self::Maker,
      Self::Preview,
      Self::List,
      Self::Banks,
      Self::Targets,
   ];

   fn id(self) -> &'static str {
      match self {
         Self::Sheet => "sheet",
         Self::Maker => "maker",
         Self::Preview => "preview",
         Self::List => "metatile_list",
         Self::Banks => "banks",
         Self::Targets => "target_preview",
      }
   }
}

/// The Tileset tab.
pub struct TilesetPanel {
   desk: Desk,
   tileset: Option<String>,
   sheet: Option<String>,
   metatile: Option<String>,
   picked: Option<Picked>,
   is_mirrored: bool,
   is_upturned: bool,
   /// The palette bank a fixed tileset's sheets are shown in, and new raw entries take.
   bank: usize,
   /// The palette bank's color a question is about.
   swatch: Option<bank_view::Swatch>,
   /// The animation chosen.
   animation: usize,
   /// The target chosen in the animation's table.
   target: Option<usize>,
   /// The tab in front below the sheet.
   format_tab: String,
   pictures: Pictures,
   sheet_view: SheetView,
   maker_view: MakerView,
   list_view: ListView,
   bank_view: BankView,
   target_view: TargetView,
   /// The canvas that is drawn or used now.
   front: View,
   /// The canvases to draw again.
   damaged: [bool; View::ALL.len()],
}

impl TilesetPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         tileset: None,
         sheet: None,
         metatile: None,
         picked: None,
         is_mirrored: false,
         is_upturned: false,
         bank: 0,
         swatch: None,
         animation: 0,
         target: None,
         format_tab: placement::TAB.to_string(),
         pictures: Pictures::default(),
         sheet_view: SheetView::default(),
         maker_view: MakerView::default(),
         list_view: ListView::default(),
         bank_view: BankView::default(),
         target_view: TargetView::default(),
         front: View::Sheet,
         damaged: [true; View::ALL.len()],
      }
   }

   /// The tileset's document.
   fn tileset_file(&self) -> Option<DocumentRef> {
      self.desk.world.tileset(self.tileset.as_ref()?).ok()
   }

   /// Reads something from the tileset; the default without one.
   fn read<T: Default>(&self, read: impl FnOnce(&Json) -> T) -> T {
      self
         .tileset_file()
         .map(|file| read(&file.data()))
         .unwrap_or_default()
   }

   fn is_fixed(&self) -> bool {
      self.read(tileset_place::is_fixed)
   }

   fn names(&self, kind: &str) -> Vec<String> {
      self.read(|tileset| {
         let names = tilesets::names(tileset, kind);
         names.into_iter().map(str::to_string).collect()
      })
   }

   fn damage(&mut self, view: View) {
      self.damaged[view as usize] = true;
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn lists(&self) -> Element {
      let rows = |names: Vec<String>| names.iter().map(|name| Row::new(name, [name])).collect();
      let chosen = |name: &Option<String>| name.clone().unwrap_or_default();
      Element::group(
         Kind::Column,
         "lists_pane",
         vec![
            Element::heading("tilesets_heading", "Tilesets"),
            Element::rows(
               "tilesets",
               chosen(&self.tileset),
               rows(self.desk.world.tileset_names()),
            )
            .growing(),
            Element::button("new_tileset", "New tileset...", ""),
            Element::heading("sheets_heading", "Sheets"),
            Element::rows("sheets", chosen(&self.sheet), rows(self.names("sheets"))).growing(),
            Element::button(
               "import_sheet",
               "Import sheet image...",
               "A PNG (or BMP, GIF...) of 8x8 tiles; its colors become the palette (up to 15)",
            ),
            Element::button(
               "from_blocks",
               "Metatiles from sheet blocks",
               "One metatile per non-empty 16x16 block of the shown sheet",
            ),
         ],
      )
      .wide(LIST_WIDTH)
   }

   /// The transparent color of the sheet, and how it is chosen.
   fn color_key(&self) -> Element {
      let entry = self.read(|tileset| {
         let sheet = tilesets::sheet(tileset, self.sheet.as_deref()?).ok()?;
         Some((sheet.has("image"), sheet.text("transparent").map(str::to_string)))
      });
      let has_image = entry.as_ref().is_some_and(|(has_image, _)| *has_image);
      let color = entry
         .as_ref()
         .and_then(|(_, color)| color.clone())
         .filter(|_| has_image);
      let text = match (&entry, &color) {
         (None, _) => String::new(),
         (_, Some(color)) => color.clone(),
         _ if has_image => "none".to_string(),
         _ => "shape sheets use palette entry 0".to_string(),
      };
      let mut parts = vec![Element::text("key_label", "Transparent color:")];
      parts.extend(color.map(|color| {
         Element::new(Kind::Color, "key_swatch", "")
            .with_value(color)
            .when(false)
      }));
      parts.push(Element::text("key_text", text));
      parts.push(
         Element::new(Kind::Toggle, "key_pick", "Pick from sheet")
            .with_value(self.sheet_view.picks_color)
            .with_tip("Click a pixel of the sheet: every pixel of that color becomes transparent")
            .when(has_image),
      );
      parts.push(Element::button("key_choose", "Choose...", "").when(has_image));
      parts.push(Element::button("key_clear", "None", "No transparent color").when(has_image));
      Element::group(Kind::Row, "color_key", parts)
   }

   fn sheet_pane(&self) -> Element {
      let picked = match (&self.picked, &self.sheet) {
         (Some(picked), _) => {
            let size = if (picked.w, picked.h) == (1, 1) {
               String::new()
            } else {
               format!(" ({}x{} tiles)", picked.w, picked.h)
            };
            format!(
               "Picked {}:{}{size}: drag it onto the metatile, or click a tile there",
               picked.sheet, picked.index
            )
         }
         _ => PICK_NOTE.to_string(),
      };
      let companions = if self.is_fixed() {
         format!("Pictures drawn with: {}", self.pictures.companions.join(", "))
      } else {
         String::new()
      };
      let mut canvas = Element::new(Kind::Canvas, View::Sheet.id(), "").with_tip(SHEET_TIP);
      canvas.grows = true;
      let mut placement = Element::group(Kind::Scroll, placement::TAB, self.placement());
      placement.label = "Fixed placement".to_string();
      let mut animations = Element::group(Kind::Split, animations::TAB, self.animations());
      animations.label = "Animations".to_string();
      Element::group(
         Kind::Column,
         "sheet_pane",
         vec![
            canvas,
            self.color_key(),
            Element::group(
               Kind::Row,
               "bank_row",
               vec![
                  Element::number("bank", "Bank:", self.bank as i64, 0, MAX_PALETTES as i64 - 1)
                     .with_tip(
                        "Fixed tileset: the palette bank the sheet is shown in, and the bank of the entries picked \
                         tiles make",
                     )
                     .when(self.is_fixed()),
                  Element::text("companions", companions),
               ],
            ),
            Element::group(
               Kind::Row,
               "picked_row",
               vec![
                  Element::text("picked", picked).growing(),
                  Element::check("flip_h", "Flip H", self.is_mirrored).with_tip(
                     "Place the picked tiles mirrored left to right (a 2x2 block mirrors as a whole)",
                  ),
                  Element::check("flip_v", "Flip V", self.is_upturned).with_tip(
                     "Place the picked tiles mirrored top to bottom (a 2x2 block mirrors as a whole)",
                  ),
               ],
            ),
            Element::group(Kind::Tabs, "format_tabs", vec![placement, animations])
               .with_value(&self.format_tab)
               .growing(),
         ],
      )
      .growing()
   }

   fn metatiles_pane(&self) -> Element {
      let name = match &self.metatile {
         Some(name) => format!("Metatile: {name}"),
         None => "No metatile chosen: drop tiles on the maker below, or New".to_string(),
      };
      let problem = self
         .pictures
         .problem
         .as_ref()
         .map(|problem| format!("Not compiling: {problem}"))
         .unwrap_or_default();
      let mut list = Element::new(Kind::Canvas, View::List.id(), "");
      list.grows = true;
      Element::group(
         Kind::Column,
         "metatiles_pane",
         vec![
            Element::heading("metatiles_heading", "Metatiles"),
            list,
            self.hovered_metatile(),
            Element::text("metatile_name", name),
            buttons(
               "metatile_buttons",
               [
                  ("new_metatile", "New", ""),
                  ("rename_metatile", "Rename...", ""),
                  ("delete_metatile", "Delete", ""),
               ],
            ),
            Element::group(
               Kind::Row,
               "maker_row",
               vec![
                  Element::new(Kind::Canvas, View::Maker.id(), "").with_tip(MAKER_TIP),
                  Element::new(Kind::Canvas, View::Preview.id(), ""),
               ],
            ),
            Element::text("maker_note", MAKER_NOTE),
            Element::text("graphics_note", GRAPHICS_NOTE),
            Element::problem("problem", problem),
         ],
      )
      .wide(METATILES_WIDTH)
   }

   fn hovered_metatile(&self) -> Element {
      Element::note("hovered_metatile", self.list_view.hover().unwrap_or_default())
   }

   // -- choices ------------------------------------------------------------------------------------------------------

   fn choose_tileset(&mut self, name: Option<String>) {
      self.tileset = name;
      self.sheet = None;
      self.metatile = None;
      self.picked = None;
      self.animation = 0;
      self.target = None;
   }

   fn choose_sheet(&mut self, name: Option<String>) {
      self.sheet = name;
      self.picked = None;
   }

   /// The picked tiles as they land, mirrored as asked.
   fn picked_block(&self, is_mirrored: bool, is_upturned: bool) -> Option<Vec<Vec<TileName>>> {
      let picked = self.picked.as_ref()?;
      let columns = self.pictures.sheet_columns(&picked.sheet)?;
      let corner = TileName {
         is_mirrored,
         is_upturned,
         ..TileName::new(&picked.sheet, picked.index)
      };
      Some(tilesets::block(&corner, columns, picked.w, picked.h))
   }

   /// Reads what a canvas event changed.
   fn after_canvas(&mut self) {
      self.desk.touch();
      self.refresh();
   }
}

impl Panel for TilesetPanel {
   fn id(&self) -> &'static str {
      "tileset"
   }

   fn title(&self) -> &'static str {
      "Tileset"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      self.tileset_file()
   }

   fn refresh(&mut self) {
      let world = Rc::clone(&self.desk.world);
      let tilesets = world.tileset_names();
      let kept = self.tileset.take().filter(|name| tilesets.contains(name));
      self.tileset = kept.or_else(|| tilesets.first().cloned());
      self.pictures.read(&world, self.tileset.as_deref());
      let known = |chosen: Option<String>, names: &[String]| {
         let kept = chosen.filter(|name| names.contains(name));
         kept.or_else(|| names.first().cloned())
      };
      let metatiles = self.names("metatiles");
      self.sheet = known(self.sheet.take(), &self.names("sheets"));
      self.metatile = known(self.metatile.take(), &metatiles);

      let file = self.tileset_file();
      let data = file.as_ref().map(|file| file.data());
      let nothing = Json::Null;
      let tileset = data.as_deref().unwrap_or(&nothing);
      self.bank = shown_bank(tileset, self.bank);
      self.pictures.show(
         tileset,
         self.sheet.as_deref(),
         self.metatile.as_deref(),
         self.bank,
      );
      let has_image = self
         .sheet
         .as_ref()
         .and_then(|name| tilesets::sheet(tileset, name).ok())
         .is_some_and(|sheet| sheet.has("image"));
      self.sheet_view.picks_color &= has_image;
      self.bank_view.read(Some(tileset));
      self
         .list_view
         .set_names(self.tileset.as_deref().unwrap_or_default(), &metatiles);
      drop(data);
      self.show_animation();
      self.damaged = [true; View::ALL.len()];
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "tileset_page",
         vec![self.lists(), self.sheet_pane(), self.metatiles_pane()],
      )
   }

   fn hover_elements(&self) -> Vec<Element> {
      vec![self.hovered_metatile(), self.hovered_color(), self.clock()]
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      self.front = View::ALL.into_iter().find(|view| view.id() == id)?;
      Some(self)
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = || input.text().filter(|text| !text.is_empty()).map(str::to_string);

      match id {
         "tilesets" => self.choose_tileset(text()),
         "sheets" => self.choose_sheet(text()),
         "format_tabs" => self.format_tab = text().unwrap_or_default(),
         "bank" => {
            if let Some(bank) = input.number().and_then(|bank| usize::try_from(bank).ok()) {
               self.bank = bank;
               self.picked = None;
            }
         }
         "flip_h" => self.is_mirrored = input.flag(),
         "flip_v" => self.is_upturned = input.flag(),
         "key_pick" => {
            self.sheet_view.picks_color = input.flag();

            if input.flag() {
               self
                  .desk
                  .say("Click the color on the sheet that should become transparent");
            }
         }
         _ => {
            let is_used = self.placement_input(id, &input) || self.animation_input(id, &input);

            if !is_used {
               self.action(id);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.take_answer(id, answer);
   }

   fn is_moving(&self) -> bool {
      self.target_view.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.target_view.tick(now) {
         self.draw_targets();
         self.damage(View::Targets);
      }
   }

   fn hidden(&mut self) {
      self.target_view.play(false);
   }
}

/// The canvas in front: every canvas acts on the whole tab.
impl Canvas for TilesetPanel {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      match self.front {
         View::Sheet => SheetView::size(&self.pictures),
         View::Maker => MakerView::size(),
         View::Preview => {
            let picture = &self.pictures.metatile;
            (picture.w as f64 * PREVIEW_ZOOM, picture.h as f64 * PREVIEW_ZOOM)
         }
         View::List => self.list_view.lay_out(view_width),
         View::Banks => self.bank_view.size(),
         View::Targets => self.target_view.size(),
      }
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      match self.front {
         View::Sheet => use_sheet(&self.pictures.sheet, self.pictures.revision),
         View::Maker | View::Preview => use_sheet(&self.pictures.metatile, self.pictures.revision),
         View::List => use_sheet(&self.pictures.atlas.image, self.pictures.atlas_revision),
         View::Banks => use_sheet(&PixelImage::default(), 0),
         View::Targets => self.target_view.sheet(use_sheet),
      }
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let picked = self.picked.as_ref();
      let shown = picked.filter(|picked| Some(&picked.sheet) == self.sheet.as_ref());

      match self.front {
         View::Sheet => self.sheet_view.draw(&self.pictures, shown),
         View::Maker => self.maker_view.draw(self.metatile.is_some(), picked),
         View::Preview => MakerView::draw_preview(&self.pictures, PREVIEW_ZOOM),
         View::List => self
            .list_view
            .draw(&self.pictures, self.metatile.as_deref(), region),
         View::Banks => self.bank_view.draw(),
         View::Targets => self.target_view.draw(),
      }
   }

   fn pointer(&mut self, event: Pointer) {
      self.damage(self.front);

      match self.front {
         View::Sheet => {
            let Some(deed) = self.sheet_view.pointer(&self.pictures, event) else {
               return;
            };

            match deed {
               SheetDeed::Pick(index, w, h) => {
                  let picked = Some(Picked {
                     sheet: self.sheet.clone().unwrap_or_default(),
                     index,
                     w,
                     h,
                  });

                  if picked == self.picked {
                     return;
                  }

                  self.picked = picked;
                  self.damage(View::Maker);
                  self.desk.touch();
               }
               SheetDeed::Color(x, y) => {
                  self.pick_color(x, y);
                  self.after_canvas();
               }
            }
         }
         View::Maker => {
            if matches!(event, Pointer::Press(crate::studio::Button::Left, ..)) && self.picked.is_none() {
               self
                  .desk
                  .say("Pick a tile on the sheet first (or drag tiles here from it)");
               return;
            }

            if let Some(stroke) = self.maker_view.pointer(event) {
               self.paint(&stroke);
               self.after_canvas();
            }
         }
         View::List => {
            if let Some(name) = self.list_view.pointer(event) {
               self.metatile = Some(name);
               self.after_canvas();
            }
         }
         View::Banks => {
            if let Some(swatch) = self.bank_view.pointer(event) {
               self.ask_bank_color(swatch);
               self.desk.touch();
            }
         }
         View::Preview | View::Targets => {}
      }
   }

   fn key(&mut self, key: &str) -> bool {
      if self.front == View::List {
         let chosen = self.list_view.step(key, self.metatile.as_deref());
         let is_used = chosen.is_some();

         if is_used {
            self.metatile = chosen;
            self.after_canvas();
         }

         return is_used;
      }

      let axis = match key {
         "H" => tilesets::Axis::Horizontal,
         "V" => tilesets::Axis::Vertical,
         _ => return false,
      };
      let Some(slot) = self.maker_view.hover().filter(|_| self.front == View::Maker) else {
         return false;
      };
      self.flip(slot, axis);
      self.after_canvas();
      true
   }

   fn carried(&mut self) -> Option<PixelImage> {
      if self.front != View::Sheet || !self.sheet_view.let_go() {
         return None;
      }

      let rows = self.picked_block(false, false)?;
      Some(self.pictures.block_picture(&rows, CARRY_ZOOM))
   }

   fn carry_over(&mut self, x: f64, y: f64) -> bool {
      self.damage(self.front);

      match self.front {
         View::Maker => self.picked.is_some() && self.maker_view.carry_over(x, y),
         View::List => self.picked.is_some(),
         _ => false,
      }
   }

   fn carry_away(&mut self) {
      self.damage(View::Maker);
      self.maker_view.carry_away();
   }

   fn drop_carried(&mut self, x: f64, y: f64) {
      match self.front {
         View::Maker => {
            if let Some(slot) = self.maker_view.drop_at(x, y) {
               self.drop_tiles(slot);
            }
         }
         View::List => self.drop_as_metatile(),
         _ => return,
      }

      self.after_canvas();
   }

   fn take_wanted(&mut self) -> Option<Rect> {
      match self.front {
         View::List => self.list_view.take_wanted(self.metatile.as_deref()),
         _ => None,
      }
   }

   fn take_damage(&mut self) -> Option<Rect> {
      let (w, h) = match self.front {
         View::List => self.list_view.size(),
         _ => self.size(0.0),
      };
      let is_damaged = std::mem::take(&mut self.damaged[self.front as usize]);
      is_damaged.then_some(Rect::new(0.0, 0.0, w, h))
   }
}
