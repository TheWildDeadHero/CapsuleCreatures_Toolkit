//! The panel of the move flags and the tags: plain names whose place is a bit.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction};
use crate::battle::structure::name_lists::NameList;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const NOTE: &str = "A move flag's place is its bit in MoveData::flags; moves tick them on Content > Moves and effect \
                    code tests them (move.has(contact)). A tag is a bit an owner gives its holder (records' tags, \
                    `tags [...]` in .ceffect). Type a name to rename it everywhere.";

const SUPPRESS: &str = "suppress";
const SUPPRESS_TIP: &str = "While a battler holding this tag is on the field the weather does not act (a \
                            weather-calming passive)";

/// The choice of no tag.
const NO_TAG: &str = "(none)";

const TABLE: &str = "table";
const NAME_COLUMN: usize = 1;

/// The question for a new name.
const ASK_NAME: &str = "add";

/// One of the lists.
struct NameBox {
   list: NameList,
   title: &'static str,
   /// What its elements' ids start with.
   prefix: &'static str,
   table: NamedTable,
   /// The names with how often each is used; nothing while the effect logic does not parse.
   counts: Vec<(String, Option<usize>)>,
   used_by: String,
}

impl NameBox {
   fn new(list: NameList, title: &'static str, prefix: &'static str, tips: [&'static str; 5]) -> Self {
      Self {
         list,
         title,
         prefix,
         table: NamedTable::new(list.word(), tips),
         counts: Vec::new(),
         used_by: String::new(),
      }
   }

   fn refresh(&mut self, desk: &Desk) {
      let project = &desk.project;
      let names = project.listed_names(self.list);
      self.table.follow(&names);
      self.counts = match project.list_name_counts(self.list) {
         Ok(counts) => counts
            .into_iter()
            .map(|(name, count)| (name, Some(count)))
            .collect(),
         Err(_) => names.into_iter().map(|name| (name, None)).collect(),
      };
      self.show_uses(desk);
   }

   fn show_uses(&mut self, desk: &Desk) {
      let Some(name) = self.table.chosen() else {
         self.used_by.clear();
         return;
      };
      self.used_by = match desk.project.list_name_uses(self.list, name) {
         Ok(users) if users.is_empty() => format!("{name} is used by: nothing"),
         Ok(users) => format!("{name} is used by: {}", users.join(", ")),
         Err(problem) => format!(
            "Uses unknown while a source does not parse ({})",
            problem.message()
         ),
      };
   }

   fn form(&self, desk: &Desk) -> Element {
      let budget = format!("{}/{} {}", self.counts.len(), self.list.most(), self.list.key());
      let budget = if self.counts.len() > self.list.most() {
         Element::problem("budget", budget)
      } else {
         Element::text("budget", budget)
      };
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Uses", CellForm::Text),
      ];
      let shown = |(index, (name, count)): (usize, &(String, Option<usize>))| {
         let count = count.map_or("?".to_string(), |count| count.to_string());
         Row::new(name, [index.to_string(), name.clone(), count])
      };
      let rows = self.counts.iter().enumerate().map(shown).collect();
      let mut elements = vec![
         budget,
         Element::table(TABLE, self.table.chosen_text(), columns, rows).growing(),
         self.table.buttons(),
         Element::note("used_by", &self.used_by),
      ];

      if self.list == NameList::Tags {
         let names = self.counts.iter().map(|(name, _)| name.clone());
         let names: Vec<String> = std::iter::once(NO_TAG.to_string()).chain(names).collect();
         let tag = desk.project.weather_suppress_tag();
         let tag = tag
            .filter(|tag| names.contains(tag))
            .unwrap_or(NO_TAG.to_string());
         elements.push(choice_of(SUPPRESS, "Weather suppressed by", &tag, names).with_tip(SUPPRESS_TIP));
      }

      Element::section("box", self.title, true, elements)
         .growing()
         .prefixed(self.prefix)
   }

   fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) {
      match (id, input) {
         (TABLE, Input::EditCell(name, NAME_COLUMN, text)) => {
            if let Some(action) = NamedTable::renamed(name, text) {
               self.act(desk, action);
            }
         }
         (SUPPRESS, Input::Value(tag)) => {
            let tag = Some(tag.as_str()).filter(|tag| *tag != NO_TAG);

            if tag != desk.project.weather_suppress_tag().as_deref() {
               desk.edit("Weather suppress tag", |project| {
                  project.set_weather_suppress_tag(tag)
               });
            }
         }
         _ => {
            if let Some(action) = self.table.input(desk, TABLE, id, input) {
               self.act(desk, action);
            }

            self.show_uses(desk);
         }
      }
   }

   fn answer(&mut self, desk: &mut Desk, id: &str, answer: &Answer) {
      if id != ASK_NAME {
         if let Some(action) = self.table.answer(id, answer) {
            self.act(desk, action);
         }

         return;
      }

      let name = answer.value("name").unwrap_or_default();
      let (list, place) = (
         self.list,
         self.table.place_after(&desk.project.listed_names(self.list)),
      );
      let added = desk.edit(&format!("Add {}", list.word()), |project| {
         project.add_list_name(list, name, place)
      });

      if added.is_some() {
         self.table.choose(name.trim());
      }
   }

   fn act(&mut self, desk: &mut Desk, action: TableAction) {
      let (list, word) = (self.list, self.list.word());

      match action {
         TableAction::Add => {
            desk.ask_name(
               ASK_NAME,
               &format!("Add {word}"),
               "Name (a lower-case identifier):",
               "",
            );
         }
         TableAction::Remove(name) => {
            desk.edit(&format!("Remove {word}"), |project| {
               project.remove_list_name(list, &name)
            });
         }
         TableAction::Rename(old, new) => {
            let renamed = desk.edit(&format!("Rename {word}"), |project| {
               project.rename_list_name(list, &old, &new)
            });

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            desk.edit(&format!("Move {word}"), |project| {
               project.move_list_name(list, &name, distance)
            });
         }
      }
   }
}

/// The panel.
pub struct FlagsPanel {
   desk: Desk,
   boxes: [NameBox; 2],
   /// The list a question is about.
   asked: usize,
}

impl FlagsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let flags = [
         "Add a move flag after the selected one",
         "Remove the selected move flag (nothing may use it)",
         "Rename it; every use follows",
         "Lower bit",
         "Higher bit",
      ];
      let tags = [
         "Add a tag after the selected one",
         "Remove the selected tag (nothing may use it)",
         "Rename it; every use follows",
         "Lower bit",
         "Higher bit",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         boxes: [
            NameBox::new(NameList::MoveFlags, "Move flags", "flags.", flags),
            NameBox::new(NameList::Tags, "Tags", "tags.", tags),
         ],
         asked: 0,
      }
   }
}

impl Panel for FlagsPanel {
   fn id(&self) -> &'static str {
      "flags"
   }

   fn title(&self) -> String {
      "Flags & Tags".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let desk = &self.desk;
      self.boxes.iter_mut().for_each(|own| own.refresh(desk));
   }

   fn form(&self) -> Element {
      let boxes = self.boxes.iter().map(|own| own.form(&self.desk)).collect();
      column(
         "flags",
         vec![
            Element::note("note", NOTE),
            row("boxes", boxes).growing(),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let own = self.boxes.iter_mut().enumerate();
      let own = own.filter_map(|(at, own)| Some((at, id.strip_prefix(own.prefix)?, own)));

      if let Some((at, id, own)) = own.last() {
         self.asked = at;
         own.input(&mut self.desk, id, &input);
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.boxes[self.asked].answer(&mut self.desk, id, answer);
   }
}
