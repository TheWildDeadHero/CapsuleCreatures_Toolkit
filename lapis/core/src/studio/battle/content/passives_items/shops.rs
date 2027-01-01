//! The shops and what they sell.

use crate::battle::Kind as ListKind;
use crate::battle::items::PRICE_KEY;
use crate::battle::shops::Shop;
use crate::json::plain;
use crate::studio::battle::{Desk, LIST_WIDTH, choice_of, column, row};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;

const NEW: &str = "shop.new";
const RENAME: &str = "shop.rename";

/// The shops with the chosen one.
#[derive(Default)]
pub struct Shops {
   chosen: Option<String>,
   /// The chosen item of the shop.
   item: usize,
   /// The item to add.
   added: String,
}

impl Shops {
   fn shop(&self, desk: &Desk) -> Option<Shop> {
      let name = self.chosen.as_ref()?;
      desk.project.shops().into_iter().find(|shop| shop.name == *name)
   }

   /// Follows what is there.
   pub fn refresh(&mut self, desk: &Desk) {
      let names = desk.project.shop_names();
      let chosen = self.chosen.take().filter(|chosen| names.contains(chosen));
      self.chosen = chosen.or(names.into_iter().next());

      if !desk.project.has_entry(ListKind::Items, &self.added) {
         let items = desk.project.names(ListKind::Items);
         self.added = items.into_iter().next().unwrap_or_default();
      }
   }

   /// Both lists.
   pub fn form(&self, desk: &Desk) -> Element {
      let project = &desk.project;
      let shops = project.shop_names().into_iter();
      let shops = shops.map(|name| Row::new(&name, [&name])).collect();
      let has_chosen = self.chosen.is_some();
      let shop = self.shop(desk);
      let sold = shop.map(|shop| shop.items).unwrap_or_default();
      let line = |(at, item): (usize, &String)| {
         let price = project.item_field(item, PRICE_KEY);
         let price = price.map_or("?".to_string(), |price| plain(&price));
         Row::new(at.to_string(), [format!("{item}  {price}")])
      };
      let rows: Vec<Row> = sold.iter().enumerate().map(line).collect();
      let has_items = self.item < rows.len();
      let left = column(
         "shop_side",
         vec![
            Element::text("shop.title", "Shops"),
            Element::rows("shop.list", self.chosen.as_deref().unwrap_or_default(), shops).growing(),
            row(
               "shop.buttons",
               vec![
                  Element::button(NEW, "New...", ""),
                  Element::button(RENAME, "Rename...", "").when(has_chosen),
                  Element::button("shop.delete", "Delete", "").when(has_chosen),
               ],
            ),
         ],
      );
      let right = column(
         "sold_side",
         vec![
            Element::text("sold.title", "Sells (at the items' prices)"),
            Element::rows("sold.list", self.item.to_string(), rows).growing(),
            row(
               "sold.buttons",
               vec![
                  choice_of("sold.item", "", &self.added, project.names(ListKind::Items)).growing(),
                  Element::button("sold.add", "Add", "").when(has_chosen && !self.added.is_empty()),
                  Element::button("sold.remove", "Remove", "").when(has_items),
               ],
            ),
            desk.errors(),
         ],
      );
      Element::group(Kind::Split, "shops", vec![left.wide(LIST_WIDTH), right.growing()]).growing()
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) {
      let text = input.text().unwrap_or_default();

      match (id, self.chosen.clone()) {
         ("shop.list", _) if !text.is_empty() => {
            self.chosen = Some(text.to_string());
            self.item = 0;
         }
         (NEW, _) => desk.ask_name(NEW, "New shop", "Name:", ""),
         (RENAME, Some(shop)) => desk.ask_name(RENAME, "Rename shop", "New name:", &shop),
         ("shop.delete", Some(shop)) => {
            desk.edit("Remove shop", |project| project.remove_shop(&shop));
         }
         ("sold.list", _) => self.item = text.parse().unwrap_or(self.item),
         ("sold.item", _) => self.added = text.to_string(),
         ("sold.add", Some(shop)) if !self.added.is_empty() => {
            let item = &self.added;
            desk.edit("Shop item", |project| project.add_shop_item(&shop, item, None));
         }
         ("sold.remove", Some(shop)) => {
            let items = self.shop(desk).map(|shop| shop.items).unwrap_or_default();

            if let Some(item) = items.get(self.item) {
               desk.edit("Shop item", |project| project.remove_shop_item(&shop, item));
            }
         }
         _ => {}
      }
   }

   /// Takes the answer to a question.
   pub fn answer(&mut self, desk: &mut Desk, id: &str, answer: &Answer) {
      let Some(name) = answer.value("name") else {
         return;
      };
      let is_done = match (id, &self.chosen) {
         (NEW, _) => desk.edit("Add shop", |project| project.add_shop(name)),
         (RENAME, Some(old)) => desk.edit("Rename shop", |project| project.rename_shop(old, name)),
         _ => None,
      };

      if is_done.is_some() {
         self.chosen = Some(name.trim().to_string());
      }
   }
}
