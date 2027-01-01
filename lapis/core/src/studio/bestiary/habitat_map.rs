//! The world's maps as small pictures, tinted where an entry lives.

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

use indexmap::IndexMap;

use crate::bestiary::Bestiary;
use crate::compilers::PixelImage;
use crate::drawing::minimap;
use crate::studio::canvas::{Canvas, Draw, Paint, Pointer, Rect};
use crate::worlds::World;

/// Side of a map's square, pixels.
const ICON: f64 = 96.0;

/// Width of a tinted map's frame.
const FRAME: f64 = 4.0;

/// Side of the room for a map's picture inside its frame.
const PICTURE: usize = 88;

/// Room for a map's name below its square.
const NAME_HEIGHT: f64 = 20.0;

/// Room between two maps.
const GAP: f64 = 16.0;

/// Characters of a name that fit below a square.
const NAME_LENGTH: usize = 15;

/// Pictures beside each other in the sheet.
const SHEET_COLUMNS: usize = 16;

/// How long maps are drawn before the window can do something else.
const DRAWING_TIME: Duration = Duration::from_millis(25);

/// Opacity of a map outside the habitat.
const DIMMED: f64 = 0.35;

/// Opacity of the tint over a map in the habitat.
const TINT: u8 = 110;

const OPAQUE: u8 = 255;
const BEHIND: Paint = Paint::of(30, 30, 34, OPAQUE);
const NAME_PAINT: Paint = Paint::of(128, 128, 128, OPAQUE);

/// The colors of the tiers, most common first; they start again after the last.
const TIER_COLORS: [[u8; 3]; 5] = [
   [40, 170, 70],
   [230, 180, 30],
   [220, 90, 40],
   [170, 60, 190],
   [60, 120, 230],
];

/// The color of a map in the habitat without a tier: an area the entry adds, or a bestiary without tiers.
const LISTED_COLOR: [u8; 3] = [80, 160, 220];

/// The color a tier tints maps with; nothing is in the habitat without a tier.
pub fn tier_color(tier: Option<usize>) -> Paint {
   tinted(tier, OPAQUE)
}

fn tinted(tier: Option<usize>, opacity: u8) -> Paint {
   let [red, green, blue] = tier.map_or(LISTED_COLOR, |tier| TIER_COLORS[tier % TIER_COLORS.len()]);
   Paint::of(red, green, blue, opacity)
}

/// The world's maps as pictures. A picture is drawn once the maps show, a few at a time, and kept until something in
/// the world besides the bestiary changes; another tint draws no map again.
#[derive(Default)]
pub struct HabitatMap {
   world: Option<Rc<World>>,
   maps: Vec<String>,
   /// The size of each map's picture in the sheet; its place there is the map's own.
   sizes: HashMap<String, (usize, usize)>,
   sheet: PixelImage,
   /// Grows with every change of the sheet.
   sheet_revision: u64,
   /// What the world was when the pictures were asked for.
   state: Vec<(String, u64)>,
   /// Maps whose pictures are not drawn yet.
   waiting: VecDeque<usize>,
   /// The maps in the habitat, with their tiers.
   tints: IndexMap<String, Option<usize>>,
   tiers: Vec<String>,
   columns: usize,
   under_pointer: Option<usize>,
   is_damaged: bool,
}

/// What the pictures depend on: the world's changed documents without the bestiary and its project.
fn world_state(bestiary: &Bestiary) -> Vec<(String, u64)> {
   let own = [bestiary.document().path(), bestiary.project().path()];
   let documents = bestiary
      .world()
      .map(|world| world.documents())
      .unwrap_or_default();
   let changed = documents
      .iter()
      .filter(|document| document.revision() > 0 && !own.contains(&document.path()));
   let mut state: Vec<_> = changed
      .map(|document| {
         (
            document.path().to_string_lossy().into_owned(),
            document.revision(),
         )
      })
      .collect();
   state.sort_unstable();
   state
}

impl HabitatMap {
   /// Shows a bestiary's maps with an entry's tints: the tier by map, for the maps in its habitat.
   pub fn show(&mut self, bestiary: &Bestiary, tints: IndexMap<String, Option<usize>>, tiers: Vec<String>) {
      let maps = bestiary.map_names();
      let state = world_state(bestiary);

      if maps != self.maps || state != self.state {
         let rows = maps.len().div_ceil(SHEET_COLUMNS);
         self.sheet = PixelImage::new(SHEET_COLUMNS * PICTURE, rows * PICTURE);
         self.sheet_revision += 1;
         self.sizes.clear();
         self.waiting = (0..maps.len()).collect();
         self.maps = maps;
         self.state = state;
         self.is_damaged = true;
      }

      if tints != self.tints || tiers != self.tiers {
         self.tints = tints;
         self.tiers = tiers;
         self.is_damaged = true;
      }

      self.world = bestiary.world().cloned();
   }

   /// Whether pictures are still to be drawn.
   pub fn is_waiting(&self) -> bool {
      !self.waiting.is_empty()
   }

   /// Draws the next pictures. A map that does not compile stays blank.
   pub fn draw_some(&mut self) {
      let start = Instant::now();

      while start.elapsed() < DRAWING_TIME {
         let (Some(world), Some(at)) = (self.world.clone(), self.waiting.pop_front()) else {
            break;
         };

         if let Ok(map) = world.compiled_map(&self.maps[at]) {
            let picture = fitted(&minimap(&map));
            let (x, y) = sheet_place(at);
            self.sheet.place(&picture, x, y);
            self.sizes.insert(self.maps[at].clone(), (picture.w, picture.h));
         }
      }

      self.sheet_revision += 1;
      self.is_damaged = true;
   }

   /// What the map under the pointer is for the entry.
   pub fn hovered(&self) -> String {
      let Some(name) = self.under_pointer.and_then(|at| self.maps.get(at)) else {
         return String::new();
      };
      let what = match self.tints.get(name) {
         None => "not in the habitat".to_string(),
         Some(tier) => match tier.and_then(|tier| self.tiers.get(tier)) {
            Some(tier) => format!("tier {tier}"),
            None => "in the habitat".to_string(),
         },
      };
      format!("{name}: {what}")
   }

   fn place(&self, at: usize) -> Rect {
      let columns = self.columns.max(1);
      let (column, row) = ((at % columns) as f64, (at / columns) as f64);
      Rect::new(
         GAP / 2.0 + column * (ICON + GAP),
         GAP / 2.0 + row * (ICON + NAME_HEIGHT + GAP),
         ICON,
         ICON,
      )
   }

   fn at(&self, x: f64, y: f64) -> Option<usize> {
      (0..self.maps.len()).find(|&at| self.place(at).touches(Rect::new(x, y, 0.0, 0.0)))
   }

   fn draw_map(&self, at: usize, out: &mut Vec<Draw>) {
      let name = &self.maps[at];
      let square = self.place(at);
      let tint = self.tints.get(name);
      out.push(Draw::fill(square, BEHIND));

      if let Some(&(w, h)) = self.sizes.get(name) {
         let (x, y) = sheet_place(at);
         let (width, height) = (w as f64, h as f64);
         let scale = PICTURE as f64 / width.max(height);
         let (shown_w, shown_h) = (width * scale, height * scale);
         let place = Rect::new(
            square.x + (ICON - shown_w) / 2.0,
            square.y + (ICON - shown_h) / 2.0,
            shown_w,
            shown_h,
         );
         let source = Rect::new(x as f64, y as f64, width, height);
         let opacity = if tint.is_some() { 1.0 } else { DIMMED };
         out.push(Draw::picture(place, source, opacity));
      }

      if let Some(&tier) = tint {
         out.push(Draw::fill(square, tinted(tier, TINT)));
         let color = tier_color(tier);
         let across = |y: f64| Rect::new(square.x, y, ICON, FRAME);
         let down = |x: f64| Rect::new(x, square.y, FRAME, ICON);
         let edges = [
            across(square.y),
            across(square.bottom() - FRAME),
            down(square.x),
            down(square.right() - FRAME),
         ];
         out.extend(edges.map(|edge| Draw::fill(edge, color)));
      }

      let mut shown: String = name.chars().take(NAME_LENGTH).collect();

      if shown.len() < name.len() {
         shown.push('…');
      }

      out.push(Draw::text(square.x, square.bottom() + FRAME, shown, NAME_PAINT));
   }
}

/// The corner of a map's picture in the sheet.
fn sheet_place(at: usize) -> (usize, usize) {
   (at % SHEET_COLUMNS * PICTURE, at / SHEET_COLUMNS * PICTURE)
}

/// A picture that is not larger than its room.
fn fitted(image: &PixelImage) -> PixelImage {
   let longest = image.w.max(image.h);

   if longest <= PICTURE {
      return image.clone();
   }

   let shorter = |side: usize| (side * PICTURE / longest).max(1);
   let mut small = PixelImage::new(shorter(image.w), shorter(image.h));

   for y in 0..small.h {
      for x in 0..small.w {
         if let Some(rgb) = image.rgb_at(x * image.w / small.w, y * image.h / small.h) {
            small.set(x, y, rgb);
         }
      }
   }

   small
}

impl Canvas for HabitatMap {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.columns = ((view_width / (ICON + GAP)) as usize).max(1);
      let rows = self.maps.len().div_ceil(self.columns);
      (
         self.columns as f64 * (ICON + GAP),
         rows as f64 * (ICON + NAME_HEIGHT + GAP),
      )
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&self.sheet, self.sheet_revision);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let mut out = Vec::new();
      let is_seen = |at: &usize| {
         let square = self.place(*at);
         region.touches(Rect::new(square.x, square.y, ICON + GAP, ICON + NAME_HEIGHT))
      };
      (0..self.maps.len())
         .filter(is_seen)
         .for_each(|at| self.draw_map(at, &mut out));
      out
   }

   fn pointer(&mut self, event: Pointer) {
      match event {
         Pointer::Move(x, y) | Pointer::Press(_, x, y) => self.under_pointer = self.at(x, y),
         Pointer::Leave => self.under_pointer = None,
         _ => {}
      }
   }

   fn take_damage(&mut self) -> Option<Rect> {
      let rows = self.maps.len().div_ceil(self.columns.max(1)) as f64;
      let whole = Rect::new(
         0.0,
         0.0,
         self.columns.max(1) as f64 * (ICON + GAP),
         rows * (ICON + NAME_HEIGHT + GAP),
      );
      std::mem::take(&mut self.is_damaged).then_some(whole)
   }
}
