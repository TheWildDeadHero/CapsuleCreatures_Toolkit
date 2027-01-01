//! What a test save's bag holds, a pocket at a time.

use super::{OpenSave, follow};
use crate::battle::Kind as ListKind;
use crate::battle::items::POCKET_KEY;
use crate::battle::test_saves::TestSave;
use crate::compilers::battle::inventory::MAX_QUANTITY;
use crate::json::{Json, plain};
use crate::studio::battle::{Desk, choice_of, row};
use crate::studio::form::{CellForm, Element, Input, Row};

/// The pocket shown, its chosen slot, and what to put into it.
pub struct Bag {
   pocket: String,
   slot: usize,
   item: String,
   count: i64,
}

impl Default for Bag {
   fn default() -> Self {
      Self {
         pocket: String::new(),
         slot: 0,
         item: String::new(),
         count: 1,
      }
   }
}

/// An item of a slot and how many of it there are.
fn cells(slot: &Json) -> [String; 2] {
   ["item", "count"].map(|key| slot.get(key).map_or("None".to_string(), plain))
}

impl Bag {
   fn items(&self, desk: &Desk) -> Vec<String> {
      let items = desk.project.list(ListKind::Items.key());
      let own = items
         .iter()
         .filter(|item| item.text(POCKET_KEY) == Some(&self.pocket));
      own.filter_map(|item| item.text("name").map(str::to_string))
         .collect()
   }

   fn slots(&self, save: Option<&TestSave>) -> Vec<Json> {
      let bag = save.map(TestSave::bag).unwrap_or_default();
      let pocket = bag.into_iter().find(|(pocket, _)| *pocket == self.pocket);
      pocket.map(|(_, slots)| slots).unwrap_or_default()
   }

   /// Follows what is there.
   pub fn refresh(&mut self, desk: &Desk, save: Option<&TestSave>) {
      follow(&mut self.pocket, &desk.project.pocket_names());
      let items = self.items(desk);
      follow(&mut self.item, &items);
      self.slot = self.slot.min(self.slots(save).len().saturating_sub(1));
      let most = self.quantity_max(desk);
      self.count = self.count.clamp(1, most.max(1));
   }

   fn quantity_max(&self, desk: &Desk) -> i64 {
      let pockets = desk.project.pockets();
      let pocket = pockets.iter().find(|pocket| pocket.name == self.pocket);
      pocket.map_or(MAX_QUANTITY, |pocket| pocket.quantity_max)
   }

   /// The pocket with the row that puts and takes.
   pub fn form(&self, desk: &Desk, save: Option<&TestSave>) -> Vec<Element> {
      let is_open = save.is_some();
      let slots = self.slots(save);
      let pockets = desk.project.pockets();
      let pocket = pockets.iter().find(|pocket| pocket.name == self.pocket);
      let info = pocket.map_or(String::new(), |pocket| {
         let (used, slots, most) = (slots.len(), pocket.capacity, pocket.quantity_max);
         format!("{used}/{slots} slots, up to {most} each")
      });
      let rows = slots.iter().enumerate();
      let rows = rows
         .map(|(at, slot)| Row::new(at.to_string(), cells(slot)))
         .collect();
      let columns = [("Item", CellForm::Text), ("Count", CellForm::Text)];
      let has_items = is_open && !self.item.is_empty();
      vec![
         row(
            "bag.pocket_row",
            vec![
               choice_of("bag.pocket", "Pocket", &self.pocket, desk.project.pocket_names()).growing(),
               Element::text("bag.info", info),
            ],
         ),
         Element::table("bag.slots", self.slot.to_string(), columns, rows)
            .when(is_open)
            .growing(),
         row(
            "bag.put_row",
            vec![
               choice_of("bag.item", "", &self.item, self.items(desk))
                  .when(is_open)
                  .growing(),
               Element::number("bag.count", "", self.count, 1, self.quantity_max(desk)).when(is_open),
               Element::button("bag.put", "Put", "").when(has_items),
               Element::button("bag.take", "Take", "").when(is_open && !slots.is_empty()),
            ],
         ),
      ]
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, open: &OpenSave, id: &str, input: &Input) {
      let text = input.text().unwrap_or_default();
      let count = self.count;

      match id {
         "pocket" => {
            self.pocket = text.to_string();
            self.slot = 0;
            self.item.clear();
         }
         "slots" => self.slot = text.parse().unwrap_or(self.slot),
         "item" => self.item = text.to_string(),
         "count" => self.count = input.number().unwrap_or(count),
         "put" if !self.item.is_empty() => {
            open.change(desk, "Put items", |save| save.put(&self.item, count));
         }
         "take" => {
            let slots = self.slots(open.save.as_ref());

            if let Some(slot) = slots.get(self.slot) {
               let [item, _] = cells(slot);
               open.change(desk, "Take items", |save| save.take(&item, Some(count)));
            }
         }
         _ => {}
      }
   }
}
