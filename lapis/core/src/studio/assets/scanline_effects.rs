//! The Scanline effects tab: what an effect that changes a register on every line does, frame by frame.

use std::rc::Rc;

use super::desk::{Desk, Panel, picture};
use super::picture_view::Over;
use super::playback::FrameBar;
use super::session::AssetSession;
use crate::animation::affine::s16;
use crate::animation::scanline::{Effect, REGISTERS, SOURCES, Screen, default_source, render};
use crate::compilers::colors::Rgb;
use crate::studio::canvas::Paint;
use crate::studio::form::{CellForm, Element, Input, Kind, Row};

/// Frames at first, and at most.
const DEFAULT_FRAMES: i64 = 60;
const MAX_FRAMES: i64 = 1000;

/// Screen pixels per pixel of the picture.
const PICTURE_ZOOM: usize = 2;

const BYTE: i64 = 0xFF;

/// Side of a layer, in pixels.
const LAYER_SIZE: i64 = 256;

/// Widths the settings and the values start with, in pixels.
const SETTINGS_WIDTH: i32 = 300;
const VALUES_WIDTH: i32 = 300;

/// The plot's canvas, its width and its colors.
const PLOT: &str = "plot";
const PLOT_WIDTH: i64 = 240;
const PAPER: Rgb = [250; 3];
const PLOT_LINE: Paint = Paint(0xFF20_60C8);
const PLOT_AXIS: Paint = Paint(0xFFA0_A0A0);

/// The bar's name.
const BAR: &str = "frames";

const WAVE: &str = "wave";
const RAMP: &str = "ramp";
const DIAMOND: &str = "diamond";

/// A setting of an effect: its place, and the table it is for.
struct Setting {
   id: &'static str,
   label: &'static str,
   range: (i64, i64),
   source: &'static str,
   field: fn(&mut Effect) -> &mut i64,
}

fn settings(screen: &Screen) -> [Setting; 10] {
   let lines = (0, screen.line_entries());
   let layer = (-LAYER_SIZE, LAYER_SIZE);
   let setting = |id, label, range, source, field| Setting {
      id,
      label,
      range,
      source,
      field,
   };
   [
      setting("start_line", "First line", lines, WAVE, |effect| {
         &mut effect.start_line
      }),
      setting("end_line", "Line after the last", lines, WAVE, |effect| {
         &mut effect.end_line
      }),
      setting("frequency", "Frequency", (1, BYTE), WAVE, |effect| {
         &mut effect.frequency
      }),
      setting("amplitude", "Amplitude", (0, BYTE), WAVE, |effect| {
         &mut effect.amplitude
      }),
      setting("delay", "Delay", (0, BYTE), WAVE, |effect| &mut effect.delay),
      setting("base", "Base value", layer, WAVE, |effect| &mut effect.base),
      setting("period", "Period", (1, LAYER_SIZE), RAMP, |effect| {
         &mut effect.period
      }),
      setting("speed", "Lines a frame", layer, RAMP, |effect| &mut effect.speed),
      setting("radius", "First radius", (0, screen.width), DIAMOND, |effect| {
         &mut effect.radius
      }),
      setting(
         "growth",
         "Radius a frame",
         (-screen.width, screen.width),
         DIAMOND,
         |effect| &mut effect.growth,
      ),
   ]
}

/// The Scanline effects tab.
pub struct ScanlineEffectsPanel {
   desk: Desk,
   screen: Screen,
   effect: Effect,
   frames: i64,
   problems: Vec<String>,
   tables: Vec<Vec<i64>>,
   bar: FrameBar,
}

impl ScanlineEffectsPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      let mut panel = Self {
         desk: Desk::new(session),
         screen: Screen::read(),
         effect: Effect::default(),
         frames: DEFAULT_FRAMES,
         problems: Vec::new(),
         tables: Vec::new(),
         bar: FrameBar::default(),
      };
      panel.compute();
      panel
   }

   fn compute(&mut self) {
      self.problems = self.effect.problems(&self.screen);
      self.tables.clear();

      if self.problems.is_empty() {
         match self.effect.tables(&self.screen, self.frames as usize) {
            Ok(tables) => self.tables = tables,
            Err(problem) => self.problems.push(problem.message().to_string()),
         }
      }

      self.bar.set_range(0, self.tables.len() as i64 - 1);
   }

   fn is_scroll(&self) -> bool {
      ["bg_x", "bg_y"].contains(&self.effect.register.as_str())
   }

   /// What a value means to the hardware.
   fn meaning(&self, value: i64) -> String {
      let (low, high) = (value & BYTE, value >> self.screen.window_shift);

      match self.effect.register.as_str() {
         _ if self.is_scroll() => format!("scroll {}", s16(value)),
         "win0_h" if low > high => format!("x {high} to {low}"),
         "win0_h" => "closed".to_string(),
         _ => format!("eva {low}, evb {high}"),
      }
   }

   fn table(&self) -> Option<&Vec<i64>> {
      self.tables.get(usize::try_from(self.bar.frame()).ok()?)
   }

   fn draw(&mut self) {
      let Some(table) = self.table().cloned() else {
         self.desk.show("picture", None, PICTURE_ZOOM);
         self.desk.show(PLOT, None, 1);
         return;
      };
      let image = render(&self.screen, &self.effect.register, &table);
      self.desk.show("picture", Some(image), PICTURE_ZOOM);
      let shown = table.iter().take(self.screen.height as usize);
      let values: Vec<i64> = if self.is_scroll() {
         shown.map(|&value| s16(value)).collect()
      } else {
         shown.map(|value| value & BYTE).collect()
      };
      let size = (PLOT_WIDTH as usize, self.screen.height as usize);
      self.desk.show_area(PLOT, size, PAPER);
      self.desk.show_over(PLOT, plot(&values));
   }

   fn settings_pane(&self) -> Element {
      let mut effect = self.effect.clone();
      let mut elements = vec![
         Element::choice("register", "Register", &effect.register, REGISTERS),
         Element::choice("source", "Table", &effect.source, SOURCES),
      ];

      for setting in settings(&self.screen) {
         let is_used = effect.source == setting.source;
         let (low, high) = setting.range;
         let value = *(setting.field)(&mut effect);
         elements.push(Element::number(setting.id, setting.label, value, low, high).when(is_used));
      }

      elements.push(Element::number(
         "frame_count",
         "Frames",
         self.frames,
         1,
         MAX_FRAMES,
      ));

      if !self.problems.is_empty() {
         elements.push(Element::problem("problems", self.problems.join("\n")));
      }

      Element::group(Kind::Column, "settings_pane", elements)
   }

   fn values(&self) -> Element {
      let table = self.table().map(Vec::as_slice).unwrap_or_default();
      let rows = table.iter().enumerate().map(|(line, &value)| {
         let name = if (line as i64) < self.screen.height {
            line.to_string()
         } else {
            format!("{line} (not shown)")
         };
         Row::new(
            line.to_string(),
            [name, format!("{value:#06x}"), self.meaning(value)],
         )
      });
      let columns = ["Line", "Value", "Meaning"].map(|title| (title, CellForm::Text));
      Element::table("values", "", columns, rows.collect()).growing()
   }
}

/// The line through values, one a row, with the axis at 0.
fn plot(values: &[i64]) -> Vec<Over> {
   let low = values.iter().copied().min().unwrap_or(0).min(0);
   let high = values.iter().copied().max().unwrap_or(0).max(0);
   let span = (high - low).max(1);
   let x = |value: i64| (value - low) * (PLOT_WIDTH - 1) / span;
   let mut over = vec![Over::Line((x(0), 0, 0, values.len() as i64), PLOT_AXIS)];
   over.extend(values.windows(2).enumerate().map(|(y, pair)| {
      let (from, to) = (x(pair[0]), x(pair[1]));
      Over::Line((from, y as i64, to - from, 1), PLOT_LINE)
   }));
   over
}

impl Panel for ScanlineEffectsPanel {
   fn id(&self) -> &'static str {
      "anim_scanline"
   }

   fn title(&self) -> &'static str {
      "Scanline effects"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.draw();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "scanline_page",
         vec![
            self.settings_pane().wide(SETTINGS_WIDTH),
            Element::group(
               Kind::Column,
               "picture_pane",
               vec![picture("picture"), self.bar.form(BAR)],
            )
            .growing(),
            Element::group(Kind::Column, "values_pane", vec![self.values(), picture(PLOT)])
               .wide(VALUES_WIDTH),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.bar.input(BAR, id, &input) {
         return;
      }

      let text = input.text().unwrap_or_default().to_string();

      match id {
         "register" => {
            self.effect.source = default_source(&text).to_string();
            self.effect.register = text;
         }
         "source" => self.effect.source = text,
         "frame_count" => self.frames = input.number().unwrap_or(self.frames),
         _ => {
            let setting = settings(&self.screen)
               .into_iter()
               .find(|setting| setting.id == id);
            let Some((setting, number)) = setting.zip(input.number()) else {
               return;
            };
            *(setting.field)(&mut self.effect) = number;
         }
      }

      self.compute();
   }

   fn hover_elements(&self) -> Vec<Element> {
      let mut elements = self.bar.moving(BAR);
      elements.push(self.values());
      elements
   }

   fn is_moving(&self) -> bool {
      self.bar.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.bar.tick(now) {
         self.draw();
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
   }
}
