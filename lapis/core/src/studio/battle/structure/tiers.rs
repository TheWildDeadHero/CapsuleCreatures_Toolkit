//! The panel of the type chart: its tiers, how they combine, and the cells.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction};
use crate::battle::Kind as ListKind;
use crate::battle::structure::tiers::{NewTier, TierRow};
use crate::compilers::PixelImage;
use crate::compilers::battle::chart::TIER_KINDS;
use crate::compilers::ruleset::contract::{COMBINE_MODES, MAX_TYPES_PER};
use crate::json::{Json, plain, short_number};
use crate::studio::battle::chart_view::{ChartView, Step, tier_shade};
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, choice_of, choices, chosen, column, row,
};
use crate::studio::canvas::{Canvas, Draw, Paint, Pointer, Rect};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::Answer;

const NOTE: &str = "A tier scales (Q8 factor, 256 = x1) or is decisive (zero: no effect; ko). The first decisive tier \
                    of a defender's types ends the matchup; the scaling ones combine as the combine mode says \
                    (exponent needs powers of two).";

const BRUSH_NOTE: &str = "Matchups (rows attack, columns defend). A click sets the tier chosen here; a right click steps \
                          to the next tier.";

const SHADE_TIP: &str = "The default shade (type #rrggbb to choose one)";

const TABLE: &str = "table";
const GRID: &str = "grid";
const BRUSH: &str = "brush";

/// The columns of the tiers that can be changed.
const NAME_COLUMN: usize = 1;
const KIND_COLUMN: usize = 2;
const Q8_COLUMN: usize = 3;
const MESSAGE_COLUMN: usize = 6;
const SHADE_COLUMN: usize = 7;

/// The default tier of a chart that names none.
const FIRST_NEUTRAL: &str = "(first x1 tier)";

/// The questions of the panel.
const ASK_NAME: &str = "add";
const ASK_REPLACEMENT: &str = "remove";

/// The elements of the settings that are messages.
const MESSAGE_OPTIONS: [&str; 2] = ["above", "below"];

/// The panel.
pub struct TiersPanel {
   desk: Desk,
   table: NamedTable,
   chart: ChartView,
   /// The tier a click gives a cell.
   brush: Option<String>,
}

impl TiersPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "Add a scaling tier at x1 after the selected one",
         "Remove the selected tier (its cells take another)",
         "Rename the selected tier; the cells follow",
         "Earlier in the list",
         "Later in the list",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("tier", tips),
         chart: ChartView::default(),
         brush: None,
      }
   }

   fn tier_table(&self, rows: &[TierRow]) -> Element {
      let messages = std::iter::once(NONE_TEXT.to_string()).chain(self.desk.project.message_keys());
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Kind", CellForm::Choice(choices(TIER_KINDS))),
         ("Q8", CellForm::Edit),
         ("Factor", CellForm::Text),
         ("Exponent", CellForm::Text),
         ("Message", CellForm::Choice(choices(messages))),
         ("Shade", CellForm::Edit),
         ("Cells", CellForm::Text),
         ("Default", CellForm::Text),
      ];
      let looks = self.desk.project.tier_looks();
      let row = |(index, row): (usize, &TierRow)| {
         let q8 = if row.q8.is_null() {
            String::new()
         } else {
            plain(&row.q8)
         };
         let cells = [
            index.to_string(),
            row.name.clone(),
            row.kind.clone(),
            q8,
            row.factor
               .map_or(String::new(), |factor| format!("x{}", short_number(factor))),
            row.exponent
               .map_or(String::new(), |exponent| exponent.to_string()),
            row.message.clone().unwrap_or(NONE_TEXT.to_string()),
            row.shade.clone().unwrap_or_default(),
            row.uses.to_string(),
            if row.is_default { "yes" } else { "" }.to_string(),
         ];
         let mut line = Row::new(&row.name, cells);
         let fixed = if row.kind == TIER_KINDS[0] {
            MESSAGE_COLUMN
         } else {
            Q8_COLUMN
         };
         line = line.with_cell_form(fixed, CellForm::Text);

         if row.shade.is_none() {
            line = line.with_cell_tip(SHADE_COLUMN, SHADE_TIP);
         }

         match looks
            .iter()
            .find(|look| look.name == row.name)
            .and_then(tier_shade)
         {
            Some(shade) => line.shaded(SHADE_COLUMN, Paint::of_manifest(Some(&shade.into()))),
            None => line,
         }
      };
      Element::table(
         TABLE,
         self.table.chosen_text(),
         columns,
         rows.iter().enumerate().map(row).collect(),
      )
      .growing()
   }

   fn settings(&self, names: &[String]) -> [Element; 2] {
      let project = &self.desk.project;
      let options = project.chart_options();
      let messages: Vec<String> = std::iter::once(NONE_TEXT.to_string())
         .chain(project.message_keys())
         .collect();
      let message = |id: &str, label: &str, value: &Option<String>| {
         choice_of(id, label, value.as_deref().unwrap_or(NONE_TEXT), &messages)
      };
      let default = options
         .default
         .as_deref()
         .filter(|_| options.is_default_given)
         .unwrap_or(FIRST_NEUTRAL);
      let defaults = std::iter::once(FIRST_NEUTRAL).chain(names.iter().map(String::as_str));
      let types = self.desk.words("type");
      let count = |id: &str, label: String, value: &Json, lowest: i64| {
         let value = value.as_integer().unwrap_or(lowest);
         Element::number(id, label, value, lowest, MAX_TYPES_PER)
      };
      [
         row(
            "settings.tiers",
            vec![
               choice_of("combine", "Combine", &options.combine, COMBINE_MODES),
               choice_of("default", "Default tier", default, defaults),
               message("above", "Above x1 says", &options.above),
               message("below", "Below x1 says", &options.below),
            ],
         ),
         row(
            "settings.types",
            vec![
               count(
                  "types_per_species",
                  format!("{types} per species"),
                  &options.types_per_species,
                  1,
               ),
               count("added_types", format!("Added {types}"), &options.added_types, 0),
            ],
         ),
      ]
   }

   fn hovered(&self) -> Element {
      Element::text("grid.hovered", self.chart.hovered_text())
   }

   fn set_field(&mut self, name: &str, field: &str, value: Json) {
      self.desk.edit(&format!("Tier {field}"), |project| {
         project.set_tier_field(name, field, &value)
      });
   }

   fn change_cell(&mut self, row: &TierRow, column: usize, text: &str) {
      let typed = text.trim();
      let name = row.name.as_str();

      match column {
         NAME_COLUMN => {
            if let Some(action) = NamedTable::renamed(name, typed) {
               self.act(action);
            }
         }
         KIND_COLUMN if typed != row.kind => {
            let kind = Some(typed).filter(|kind| *kind != TIER_KINDS[0]);
            self.set_field(name, "decisive", kind.into());
         }
         Q8_COLUMN => match typed.parse::<i64>() {
            Ok(value) if row.q8 == Json::Integer(value) => {}
            Ok(value) => self.set_field(name, "q8", value.into()),
            Err(_) => self.desk.say("Q8 is a whole number (256 = x1)."),
         },
         MESSAGE_COLUMN if chosen(typed) != row.message.as_deref() => {
            self.set_field(name, "message", chosen(typed).into());
         }
         SHADE_COLUMN if chosen(typed) != row.shade.as_deref() => {
            self.set_field(name, "shade", chosen(typed).into());
         }
         _ => {}
      }
   }

   fn set_option(&mut self, option: &str, value: Json) {
      let options = self.desk.project.chart_options();
      let now = match option {
         "combine" => options.combine.into(),
         "default" => options.default.filter(|_| options.is_default_given).into(),
         "types_per_species" => options.types_per_species,
         "added_types" => options.added_types,
         "above" => options.above.into(),
         _ => options.below.into(),
      };

      if now != value {
         self.desk.edit("Chart setting", |project| {
            project.set_chart_option(option, &value)
         });
      }
   }

   fn remove(&mut self, name: &str, replacement: Option<&str>) {
      self
         .desk
         .edit("Remove tier", |project| project.remove_tier(name, replacement));
   }

   fn act(&mut self, action: TableAction) {
      let project = Rc::clone(&self.desk.project);

      match action {
         TableAction::Add => self.desk.ask_name(ASK_NAME, "Add tier", "Name:", ""),
         TableAction::Remove(name) => {
            let own = project.tiers().into_iter().find(|row| row.name == name);

            if own.is_none_or(|row| row.uses == 0 && !row.is_default) {
               self.remove(&name, None);
               return;
            }

            let mut others = project.tier_names();
            others.retain(|other| *other != name);
            let label = format!("Cells naming {name} take:");
            self
               .desk
               .ask_choice(ASK_REPLACEMENT, "Remove tier", &label, &others, false);
         }
         TableAction::Rename(old, new) => {
            let renamed = self
               .desk
               .edit("Rename tier", |project| project.rename_tier(&old, &new));

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            self
               .desk
               .edit("Move tier", |project| project.move_tier(&name, distance));
         }
      }
   }

   fn add(&mut self, name: &str) {
      let new = NewTier {
         name,
         index: self.table.place_after(&self.desk.project.tier_names()),
         ..NewTier::default()
      };
      let added = self.desk.edit("Add tier", |project| project.add_tier(&new));

      if added.is_some() {
         self.table.choose(name.trim());
      }
   }

   /// A click in the chart: the main button gives the cell the chosen tier, the other one the next tier.
   fn click(&mut self, step: Step) {
      let project = Rc::clone(&self.desk.project);
      let names = project.names(ListKind::Types);
      let (Some(attacker), Some(defender)) = (names.get(step.attacker), names.get(step.defender)) else {
         return;
      };
      let tier = if step.is_main_button() {
         self.brush.clone()
      } else {
         project.next_tier(attacker, defender, 1).ok()
      };

      if let Some(tier) = tier.map(Json::from)
         && project.matchup(attacker, defender) != tier
      {
         self.desk.edit("Type chart", |project| {
            project.set_matchup(attacker, defender, &tier)
         });
      }

      self.refresh();
   }
}

impl Panel for TiersPanel {
   fn id(&self) -> &'static str {
      "chart"
   }

   fn title(&self) -> String {
      "Tiers & Chart".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let names = self.desk.project.tier_names();
      self.table.follow(&names);
      self.chart.read(&self.desk.project);

      if !self.brush.as_ref().is_some_and(|brush| names.contains(brush)) {
         self.brush = names.first().cloned();
      }
   }

   fn form(&self) -> Element {
      let rows = self.desk.project.tiers();
      let names: Vec<String> = rows.iter().map(|row| row.name.clone()).collect();
      let [tiers, types] = self.settings(&names);
      let brush = self.brush.as_deref().unwrap_or_default();
      column(
         "chart",
         vec![
            Element::note("note", NOTE),
            self.tier_table(&rows),
            self.table.buttons(),
            tiers,
            types,
            Element::note("brush.note", BRUSH_NOTE),
            choice_of(BRUSH, "A click sets", brush, &names),
            Element::new(Kind::Canvas, GRID, "").growing(),
            self.hovered(),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn hover_elements(&self) -> Vec<Element> {
      vec![self.hovered()]
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == GRID).then_some(self)
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         (TABLE, Input::EditCell(name, column, text)) => {
            let own = self
               .desk
               .project
               .tiers()
               .into_iter()
               .find(|row| row.name == *name);

            if let Some(row) = own {
               self.change_cell(&row, *column, text);
            }
         }
         (BRUSH, Input::Value(tier)) => self.brush = Some(tier.clone()),
         ("combine", Input::Value(mode)) => self.set_option(id, mode.as_str().into()),
         ("default", Input::Value(tier)) => {
            let tier = Some(tier.as_str()).filter(|tier| *tier != FIRST_NEUTRAL);
            self.set_option(id, tier.into());
         }
         ("types_per_species" | "added_types", _) => {
            if let Some(count) = input.number() {
               self.set_option(id, count.into());
            }
         }
         (option, Input::Value(key)) if MESSAGE_OPTIONS.contains(&option) => {
            self.set_option(option, chosen(key).into());
         }
         _ => {
            if let Some(action) = self.table.input(&mut self.desk, TABLE, id, &input) {
               self.act(action);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let name = answer.value("name").unwrap_or_default();

      match id {
         ASK_NAME if !name.trim().is_empty() => self.add(name),
         ASK_NAME => {}
         ASK_REPLACEMENT => {
            let own = self.table.chosen_text();
            self.remove(&own, Some(name));
         }
         _ => {
            if let Some(action) = self.table.answer(id, answer) {
               self.act(action);
            }
         }
      }
   }
}

/// The chart, whose clicks are edits.
impl Canvas for TiersPanel {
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
         self.click(step);
      }
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.chart.take_damage()
   }
}
