//! The panel of what a creature carries, the passives and the items, and of the shops.

mod items;
mod shops;

use std::rc::Rc;

use items::ItemFields;
use shops::Shops;

use crate::battle::Kind as ListKind;
use crate::compilers::battle::pipelines::OwnerList;
use crate::json::Json;
use crate::studio::battle::parts::HandlersBox;
use crate::studio::battle::{BattleSession, Desk, EntryList, Panel, column, row};
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::Answer;

/// The tabs.
const PASSIVES: &str = "passives";
const ITEMS: &str = "items";
const SHOPS: &str = "shops";

/// The key that tells that the battle does not show when a holder acts.
const ANNOUNCE_KEY: &str = "announce";

/// The parts passives and items share.
struct Holders {
   kind: ListKind,
   list: OwnerList,
   entries: EntryList,
   handlers: HandlersBox,
}

impl Holders {
   fn new(kind: ListKind, list: OwnerList) -> Self {
      Self {
         kind,
         list,
         entries: EntryList::new(kind),
         handlers: HandlersBox::new(list),
      }
   }

   fn refresh(&mut self, desk: &Desk) {
      self.entries.refresh(&desk.project);
      self.handlers.show(self.entries.chosen());
   }

   fn fields(&self, desk: &Desk) -> Vec<Element> {
      let project = &desk.project;
      let name = self.entries.chosen();
      let entry = name.and_then(|name| project.entry(self.kind, name).ok());
      let is_announced = entry
         .as_ref()
         .is_some_and(|entry| entry.get(ANNOUNCE_KEY) != Some(&Json::Bool(false)));
      let users = name.map(|name| project.references(self.kind, name, None).unwrap_or_default());
      let users = users.map_or(String::new(), |users| {
         let users = if users.is_empty() {
            "nothing".to_string()
         } else {
            users.join(", ")
         };
         format!("Named by: {users}")
      });
      let announced = Element::check(
         "announced",
         "Announced (the battle shows it when its logic says announce;)",
         is_announced,
      );
      let logic = Element::button("logic", "Logic...", "Show its .ceffect logic on Logic > Effects");
      vec![
         announced.when(name.is_some()),
         self.handlers.form(desk),
         Element::text("used_by", users),
         row("logic_row", vec![logic.when(name.is_some())]),
      ]
   }

   fn form(&self, desk: &Desk, more: Vec<Element>) -> Element {
      let mut fields = self.fields(desk);
      fields.extend(more);
      fields.push(desk.errors());
      let fields = Element::group(Kind::Scroll, "details", vec![column("fields", fields)]);
      Element::group(
         Kind::Split,
         "holders",
         vec![self.entries.form(desk), fields.growing()],
      )
      .growing()
   }

   /// Takes what the user did with an element. Tells whether it was one of these.
   fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      if self.entries.input(desk, id, input) || self.handlers.input(desk, id, input) {
         return true;
      }

      let Some(name) = self.entries.chosen() else {
         return false;
      };

      match id {
         "announced" => {
            let is_on = input.flag();
            desk.edit("Announce", |project| {
               project.set_announced(self.kind, name, is_on)
            });
         }
         "logic" => desk.open_logic(&format!("{}:{name}", self.list.kind())),
         _ => return false,
      }

      true
   }
}

/// The panel.
pub struct PassivesItemsPanel {
   desk: Desk,
   front: &'static str,
   passives: Holders,
   items: Holders,
   item_fields: ItemFields,
   shops: Shops,
}

impl PassivesItemsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         front: PASSIVES,
         passives: Holders::new(ListKind::Passives, OwnerList::Passives),
         items: Holders::new(ListKind::Items, OwnerList::Items),
         item_fields: ItemFields::default(),
         shops: Shops::default(),
      }
   }

   /// The tabs: id and title.
   fn tabs(&self) -> [(&'static str, String); 3] {
      [
         (PASSIVES, self.desk.words("passive")),
         (ITEMS, self.desk.words("item")),
         (SHOPS, "Shops".to_string()),
      ]
   }
}

impl Panel for PassivesItemsPanel {
   fn id(&self) -> &'static str {
      "passives_items"
   }

   fn title(&self) -> String {
      format!("{} / {}", self.desk.words("passive"), self.desk.words("item"))
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.passives.refresh(&self.desk);
      self.items.refresh(&self.desk);
      self.item_fields.refresh(&self.desk, self.items.entries.chosen());
      self.shops.refresh(&self.desk);
   }

   fn form(&self) -> Element {
      let desk = &self.desk;
      let shown = |(id, title): (&'static str, String)| {
         let inside = match id {
            _ if id != self.front => Vec::new(),
            PASSIVES => vec![self.passives.form(desk, Vec::new())],
            ITEMS => {
               let item = self.items.entries.chosen();
               let more = item.map(|item| self.item_fields.form(desk, item));
               vec![self.items.form(desk, more.unwrap_or_default())]
            }
            _ => vec![self.shops.form(desk)],
         };
         let mut tab = Element::group(Kind::Column, id, inside);
         tab.label = title;
         tab
      };
      Element::group(Kind::Tabs, "tabs", self.tabs().map(shown).to_vec())
         .with_value(self.front)
         .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let desk = &mut self.desk;

      if id == "tabs" {
         let wanted = input.text().unwrap_or_default();
         let tab = [PASSIVES, ITEMS, SHOPS]
            .into_iter()
            .find(|tab| wanted.ends_with(tab));
         self.front = tab.unwrap_or(self.front);
         return;
      }

      match self.front {
         PASSIVES => {
            self.passives.input(desk, id, &input);
         }
         ITEMS => {
            let is_taken = self.items.input(desk, id, &input);

            if let Some(item) = self.items.entries.chosen().filter(|_| !is_taken) {
               self.item_fields.input(desk, item, id, &input);
            }
         }
         _ => self.shops.input(desk, id, &input),
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let desk = &mut self.desk;

      match self.front {
         PASSIVES => {
            self.passives.entries.answer(desk, id, answer);
         }
         ITEMS => {
            self.items.entries.answer(desk, id, answer);
         }
         _ => self.shops.answer(desk, id, answer),
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      let project = &self.desk.project;

      if self.passives.entries.choose(project, what) {
         self.front = PASSIVES;
         return true;
      }

      let is_item = self.items.entries.choose(project, what);

      if is_item {
         self.front = ITEMS;
      }

      is_item
   }
}
