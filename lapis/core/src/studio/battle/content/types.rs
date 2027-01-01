//! The panel of the types with their chart.

use std::rc::Rc;

use crate::battle::Kind as ListKind;
use crate::compilers::PixelImage;
use crate::compilers::battle::common::U8_MAX;
use crate::json::Json;
use crate::studio::battle::chart_view::{ChartView, Step};
use crate::studio::battle::{BattleSession, Desk, EntryList, Panel, column};
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::Answer;

const CHART_NOTE: &str = "Type chart: rows attack, columns defend; a cell shows its tier (blank: the default). Click \
                          steps to the next tier, right click goes back (tiers: Structure > Tiers & Chart).";

/// The canvas of the chart.
const CHART: &str = "chart";

/// The panel.
pub struct TypesPanel {
   desk: Desk,
   entries: EntryList,
   chart: ChartView,
}

impl TypesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         entries: EntryList::new(ListKind::Types),
         chart: ChartView::default(),
      }
   }

   fn step(&mut self, step: Step) {
      let project = Rc::clone(&self.desk.project);
      let names = project.names(ListKind::Types);

      if project.tier_names().is_empty() {
         return;
      }

      if let (Some(attacker), Some(defender)) = (names.get(step.attacker), names.get(step.defender)) {
         self.desk.edit("Type chart", |project| {
            let next = project.next_tier(attacker, defender, step.distance)?;
            project.set_matchup(attacker, defender, &next.into())
         });
      }

      self.chart.read(&project);
   }
}

impl Panel for TypesPanel {
   fn id(&self) -> &'static str {
      "types"
   }

   fn title(&self) -> String {
      self.desk.project.kind_label(ListKind::Types, true)
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.entries.refresh(&self.desk.project);
      self.chart.read(&self.desk.project);
   }

   fn form(&self) -> Element {
      let chosen = self.entries.chosen();
      let entry = chosen.and_then(|name| self.desk.project.entry(ListKind::Types, name).ok());
      let color = entry.as_ref().and_then(|entry| entry.integer("color"));
      let details = column(
         "details",
         vec![
            Element::number("color", "Color index", color.unwrap_or_default(), 0, U8_MAX)
               .when(entry.is_some()),
            Element::note("chart.note", CHART_NOTE),
            Element::new(Kind::Canvas, CHART, "").growing(),
            self.hovered(),
            self.desk.errors(),
         ],
      );
      Element::group(
         Kind::Split,
         "types",
         vec![self.entries.form(&self.desk), details.growing()],
      )
      .growing()
   }

   fn hover_elements(&self) -> Vec<Element> {
      vec![self.hovered()]
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == CHART).then_some(self)
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.entries.input(&mut self.desk, id, &input) || id != "color" {
         return;
      }

      if let (Some(name), Some(color)) = (self.entries.chosen(), input.number()) {
         let color = Some(Json::from(color));
         self
            .desk
            .set_field(ListKind::Types, name, "color", color, "Set color");
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.entries.answer(&mut self.desk, id, answer);
   }

   fn choose(&mut self, what: &str) -> bool {
      self.entries.choose(&self.desk.project, what)
   }
}

impl TypesPanel {
   fn hovered(&self) -> Element {
      Element::text("chart.hovered", self.chart.hovered_text())
   }
}

/// The chart, whose clicks are edits.
impl Canvas for TypesPanel {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.chart.size(view_width)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      self.chart.sheet(use_sheet);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      self.chart.draw(region)
   }

   fn pointer(&mut self, event: Pointer) {
      self.chart.pointer(event);

      if let Some(step) = self.chart.take_step() {
         self.step(step);
      }
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.chart.take_damage()
   }
}
