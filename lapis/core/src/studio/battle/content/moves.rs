//! The panel of the moves: what each is, what it costs, and the points it handles.

use std::rc::Rc;

use crate::battle::Kind as ListKind;
use crate::battle::structure::move_costs::CostRow;
use crate::compilers::battle::common::{PERCENT, U16_MAX};
use crate::compilers::battle::content::{MAX_PRIORITY, TARGETS};
use crate::compilers::battle::pipelines::OwnerList;
use crate::compilers::battle::resources::{DEFAULT_COST, storage_max};
use crate::json::{Json, plain, repr_text};
use crate::studio::battle::parts::HandlersBox;
use crate::studio::battle::{BattleSession, Desk, EntryList, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Kind, MenuItem, Row, Tone};
use crate::studio::page::Answer;

/// What the ids of elements that stand once per name start with.
const FLAG: &str = "flag:";
const BASE: &str = "base:";

/// The table of what a move pays.
const COSTS: &str = "costs.table";
const COST_COLUMN: usize = 1;

/// The entry of its menu that lets a cost follow the default.
const DEFAULT_ITEM: &str = "";

/// Whose resource a move's own is.
const MOVE_SCOPE: &str = "move";

const FALLBACK_NOTE: &str = "the fallback move (rules.fallback_move) pays nothing";
const COST_TIP: &str = "a whole number (0: free) or a named formula of (value, max); empty: the default";
const LOGIC_POINTER: &str = "What the move does is its effect logic: its block in the battle's .ceffect sources. Edit \
                             it in Logic > Effects (or with: battle FILE effect show|set \"move:NAME\").";

/// The panel.
pub struct MovesPanel {
   desk: Desk,
   entries: EntryList,
   handlers: HandlersBox,
}

impl MovesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         entries: EntryList::new(ListKind::Moves),
         handlers: HandlersBox::new(OwnerList::Moves),
      }
   }

   fn entry(&self) -> Option<Json> {
      let name = self.entries.chosen()?;
      let entry = self.desk.project.entry(ListKind::Moves, name).ok()?;
      Some(entry.clone())
   }

   fn set(&mut self, key: &str, value: Option<Json>, label: &str) {
      if let Some(name) = self.entries.chosen() {
         self.desk.set_field(ListKind::Moves, name, key, value, label);
      }
   }

   /// The flags the structure declares.
   fn declared_flags(&self) -> Vec<String> {
      let flags = self.desk.project.value("move_flags");
      let flags = flags.as_ref().and_then(|flags| flags.as_array());
      let names = flags.into_iter().flatten().filter_map(Json::as_text);
      names.map(str::to_string).collect()
   }

   fn set_flag(&mut self, entry: &Json, flag: &str, is_on: bool) {
      let declared = self.declared_flags();
      let own = entry.entries("flags");
      let is_own = |flag: &str| own.iter().any(|own| own.as_text() == Some(flag));
      let kept = declared
         .iter()
         .filter(|known| if *known == flag { is_on } else { is_own(known) });
      let undeclared = own.iter().filter(|own| {
         !own
            .as_text()
            .is_some_and(|own| declared.iter().any(|known| known == own))
      });
      let flags = kept
         .map(|flag| Json::from(flag.as_str()))
         .chain(undeclared.cloned());
      self.set("flags", Some(Json::Array(flags.collect())), "Set flags");
   }

   // -- costs --------------------------------------------------------------------------------------------------------

   fn base_row(&self, name: &str) -> Option<Element> {
      let bases = self.desk.project.move_bases(Some(name)).unwrap_or_default();
      let boxes = bases.iter().map(|base| {
         let value = base.value.as_ref().and_then(Json::as_integer).unwrap_or_default();
         let tip = format!(
            "the move's {} field: the base of the move resource {}",
            repr_text(&base.field),
            repr_text(&base.resource)
         );
         let id = format!("{BASE}{}", base.resource);
         Element::number(id, &base.resource, value, 0, storage_max(MOVE_SCOPE)).with_tip(tip)
      });
      let boxes: Vec<Element> = std::iter::once(Element::text("bases.title", "Bases"))
         .chain(boxes)
         .collect();
      (boxes.len() > 1).then(|| row("bases", boxes))
   }

   fn cost_row(cost: &CostRow, formulas: &[String]) -> Row {
      let amount = plain(&cost.amount);
      let is_free = cost.amount.as_integer() == Some(0);
      let source = match (cost.is_fallback, cost.is_default, is_free) {
         (true, ..) => FALLBACK_NOTE.to_string(),
         (false, true, true) => "default: pays nothing".to_string(),
         (false, true, false) => "default".to_string(),
         (false, false, _) => "this move".to_string(),
      };
      let label = format!("{} ({})", cost.resource, cost.scope);
      let tone = if cost.is_default { Tone::Faint } else { Tone::Plain };
      let (tip, form) = if cost.is_fallback {
         (FALLBACK_NOTE, CellForm::Text)
      } else {
         (COST_TIP, CellForm::Suggest(formulas.to_vec()))
      };
      Row::new(&cost.resource, [label, amount, source])
         .with_cell_tip(COST_COLUMN, tip)
         .with_cell_form(COST_COLUMN, form)
         .with_cell_tone(COST_COLUMN, tone)
   }

   fn costs(&self, name: &str) -> Element {
      let costs = self.desk.project.move_costs(name).unwrap_or_default();
      let columns = ["Resource", "Cost", "From"].map(|title| (title, CellForm::Text));
      let formulas = self.desk.project.resource_formulas();
      let rows = costs.iter().map(|cost| Self::cost_row(cost, &formulas)).collect();
      let tip = format!("The move pays the engine's default: {DEFAULT_COST} of every move resource");
      let has_own = costs.iter().any(|cost| !cost.is_default);
      let parts = vec![
         Element::table(COSTS, "", columns, rows),
         Element::button("reset_cost", "Default cost", tip).when(has_own),
      ];
      Element::section("costs", "Cost", true, parts)
   }

   fn set_cost(&mut self, name: &str, resource: &str, text: &str) {
      let text = text.trim();
      let costs = self.desk.project.move_costs(name).unwrap_or_default();
      let own = costs.iter().find(|cost| cost.resource == resource);
      let is_same = |cost: &CostRow| plain(&cost.amount) == text || (cost.is_default && text.is_empty());

      if own.is_some_and(is_same) {
         return;
      }

      let amount = (!text.is_empty()).then_some(Json::from(text));
      self.desk.edit(&format!("Set {resource} cost"), |project| {
         project.set_move_cost(name, resource, amount.as_ref())
      });
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn details(&self) -> Vec<Element> {
      let (Some(name), Some(entry)) = (self.entries.chosen(), self.entry()) else {
         return vec![self.desk.errors()];
      };
      let project = &self.desk.project;
      let number = |key: &str| entry.integer(key).unwrap_or_default();
      let own_type = entry.text("type").unwrap_or_default();
      let category = project.move_category(&entry).unwrap_or_default();
      let types = project.names(ListKind::Types);
      let categories = project.names(ListKind::Categories);
      let accuracy = entry.get("accuracy");
      let never_misses = accuracy.is_some_and(Json::is_null);
      let accuracy = accuracy.and_then(Json::as_integer).unwrap_or(PERCENT);
      let target = entry.text("target").unwrap_or(TARGETS[0]);
      let flags = entry.entries("flags");
      let check = |flag: &String| {
         let is_own = flags.iter().any(|own| own.as_text() == Some(flag));
         Element::check(format!("{FLAG}{flag}"), flag, is_own)
      };
      let declared = self.declared_flags();
      let checks = declared.iter().map(check);
      let mut elements = vec![
         row(
            "kinds",
            vec![
               choice_of("type", &self.desk.word("type"), own_type, types),
               choice_of("category", &self.desk.word("category"), &category, categories),
            ],
         ),
         row(
            "strength",
            vec![
               Element::number("power", "Power", number("power"), 0, U16_MAX),
               Element::number("accuracy", "Accuracy %", accuracy, 1, PERCENT).when(!never_misses),
               Element::check("never_misses", "never misses", never_misses),
            ],
         ),
      ];
      elements.extend(self.base_row(name));
      elements.extend([
         row(
            "use",
            vec![
               Element::number(
                  "priority",
                  "Priority",
                  number("priority"),
                  -MAX_PRIORITY,
                  MAX_PRIORITY,
               ),
               choice_of("target", "Target", target, TARGETS),
               Element::number(
                  "crit_stage",
                  "Crit stage",
                  number("crit_stage"),
                  0,
                  project.crit_stage_max(),
               ),
            ],
         ),
         row(
            "flags",
            std::iter::once(Element::text("flags.title", "Flags"))
               .chain(checks)
               .collect(),
         ),
         self.costs(name),
         row(
            "logic",
            vec![
               Element::note("logic.note", LOGIC_POINTER),
               Element::button("logic.open", "Open effect logic", "Show it on Logic > Effects"),
            ],
         ),
         self.handlers.form(&self.desk),
         self.desk.errors(),
      ]);
      elements
   }
}

impl Panel for MovesPanel {
   fn id(&self) -> &'static str {
      "moves"
   }

   fn title(&self) -> String {
      self.desk.project.kind_label(ListKind::Moves, true)
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.entries.refresh(&self.desk.project);
      self.handlers.show(self.entries.chosen());
   }

   fn form(&self) -> Element {
      let details = Element::group(Kind::Scroll, "details", vec![column("fields", self.details())]);
      Element::group(
         Kind::Split,
         "moves",
         vec![self.entries.form(&self.desk), details.growing()],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let is_done =
         self.entries.input(&mut self.desk, id, &input) || self.handlers.input(&mut self.desk, id, &input);

      if is_done {
         return;
      }

      let (Some(name), Some(entry)) = (self.entries.chosen().map(str::to_string), self.entry()) else {
         return;
      };
      let text = input.text().unwrap_or_default().to_string();

      match id {
         "type" | "category" | "target" => self.set(id, Some(text.into()), &format!("Set {id}")),
         "power" | "accuracy" | "priority" | "crit_stage" => {
            if let Some(number) = input.number() {
               self.set(id, Some(number.into()), &format!("Set {id}"));
            }
         }
         "never_misses" => {
            let value = if input.flag() { Json::Null } else { PERCENT.into() };
            self.set("accuracy", Some(value), "Accuracy");
         }
         "reset_cost" => {
            self
               .desk
               .edit("Default cost", |project| project.reset_move_cost(&name));
         }
         COSTS => {
            if let Input::EditCell(resource, COST_COLUMN, text) = &input {
               self.set_cost(&name, resource, text);
            }
         }
         "logic.open" => self.desk.open_logic(&format!("move:{name}")),
         _ => {
            if let Some(flag) = id.strip_prefix(FLAG) {
               self.set_flag(&entry, flag, input.flag());
            } else if let (Some(resource), Some(number)) = (id.strip_prefix(BASE), input.number()) {
               let bases = self.desk.project.move_bases(Some(&name)).unwrap_or_default();
               let base = bases.into_iter().find(|base| base.resource == resource);
               base.iter().for_each(|base| {
                  self.set(&base.field, Some(number.into()), &format!("Set {resource} base"));
               });
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.entries.answer(&mut self.desk, id, answer);
   }

   fn row_menu(&self, id: &str, row: Option<&str>) -> Vec<MenuItem> {
      let costs = self
         .entries
         .chosen()
         .and_then(|name| self.desk.project.move_costs(name).ok())
         .unwrap_or_default();
      let own = costs
         .iter()
         .find(|cost| Some(cost.resource.as_str()) == row && !cost.is_fallback);
      let (COSTS, Some(own)) = (id, own) else {
         return Vec::new();
      };
      let now = plain(&own.amount);
      let formulas = self.desk.project.resource_formulas().into_iter();
      std::iter::once(MenuItem::new(DEFAULT_ITEM, "The default").marked(own.is_default))
         .chain(formulas.map(|name| MenuItem::new(&name, &name).marked(name == now)))
         .collect()
   }

   fn menu_chosen(&mut self, _id: &str, row: Option<&str>, item: &str) {
      if let (Some(name), Some(resource)) = (self.entries.chosen().map(str::to_string), row) {
         self.set_cost(&name, resource, item);
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      self.entries.choose(&self.desk.project, what)
   }
}
