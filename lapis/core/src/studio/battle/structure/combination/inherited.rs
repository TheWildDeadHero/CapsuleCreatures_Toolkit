//! What a result inherits by choice: its moves, and any other list a creature stores.

use super::{CombinationPanel, list_buttons, tab, text_of};
use crate::battle::structure::combination::{
   MoveSettings, ROLE_KEY, SourceSettings, amount_roles, list_text, lists_of, names_text, parse_names,
   record_roles, sources_of,
};
use crate::compilers::battle::combine::{
   CHOOSERS, ENTRY, ENTRY_PARTS, FROM_KEY, LIST_ENTRIES, LIST_NAMES, MOVE_SOURCES, OWN_NAMES,
};
use crate::compilers::battle::layout::is_per_stat;
use crate::json::Json;
use crate::studio::battle::{NONE_TEXT, cell_choice, choice_of, chosen, row};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::Answer;

/// The pages inside the tab of the moves.
pub(super) const TABS: &str = "inherited";
/// The page of the moves.
pub(super) const MOVES_PAGE: &str = "inherited.moves";
const LISTS_PAGE: &str = "inherited.lists";

/// Most a limit of moves can be; 0 is the layout's move slots.
const MAX_MOVE_LIMIT: i64 = 16;

/// The choice for every input.
const ANY_INPUT: &str = "every input";

const MOVE_CHOOSER: &str = "moves.chooser";
const MOVE_LIMIT: &str = "moves.limit";
const MOVE_FILL: &str = "moves.fill";
const MOVE_PUSH: &str = "moves.push";
const SOURCES: &str = "moves.sources";

/// The columns of the sources that can be changed.
const USED_COLUMN: usize = 1;
const LIMIT_COLUMN: usize = 2;
const ALL_COLUMN: usize = 3;
const FROM_COLUMN: usize = 4;

const LISTS: &str = "lists";
const ADD_LIST: &str = "list.add";

/// What the ids of a list's parts start with; the part's key follows.
const PART_PREFIX: &str = "list.part.";

/// A source as the page shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ShownSource {
   is_there: bool,
   is_used: bool,
   limit: i64,
   takes_all: bool,
   role: Option<String>,
}

/// A source of a method by its kind.
fn source_of(method: &Json, kind: &str) -> ShownSource {
   let sources = sources_of(method);
   let Some(source) = sources.iter().rfind(|source| source.text("kind") == Some(kind)) else {
      return ShownSource::default();
   };
   ShownSource {
      is_there: true,
      is_used: source.get("on").is_none_or(Json::is_true),
      limit: source.integer("limit").unwrap_or_default(),
      takes_all: source.get("all").is_some_and(Json::is_true),
      role: source
         .text(FROM_KEY)
         .filter(|role| !role.is_empty())
         .map(str::to_string),
   }
}

/// A choice of an input by its role, or every one.
fn with_any(roles: Vec<String>) -> impl Iterator<Item = String> {
   std::iter::once(ANY_INPUT.to_string()).chain(roles)
}

/// The role of a chosen input.
fn input_of(text: &str) -> Option<&str> {
   Some(text).filter(|text| !text.is_empty() && *text != ANY_INPUT)
}

impl CombinationPanel {
   /// Keeps the chosen list, or chooses the first.
   pub(super) fn follow_list(&mut self) {
      let lists = self.method.iter().flat_map(|(method, _)| lists_of(method));
      let roles: Vec<String> = lists.map(|list| text_of(list, ROLE_KEY)).collect();

      if self.list_role.as_ref().is_none_or(|role| !roles.contains(role)) {
         self.list_role = roles.into_iter().next();
      }
   }

   pub(super) fn inherited_tab(&self, method: &Json) -> Element {
      let pages = vec![self.moves_page(method), self.lists_page(method)];
      let pages = Element::group(Kind::Tabs, TABS, pages).with_value(&self.inherited_tab);
      Element {
         label: "Moves".to_string(),
         ..Element::group(Kind::Column, "inherited.page", vec![pages.growing()])
      }
   }

   // -- moves --------------------------------------------------------------------------------------------------------

   fn moves_page(&self, method: &Json) -> Element {
      let moves = method.get("moves");
      let part = |key: &str| moves.and_then(|moves| moves.get(key));
      let chooser = part("chooser").and_then(Json::as_text).unwrap_or(CHOOSERS[0]);
      let limit = part("limit").and_then(Json::as_integer).unwrap_or_default();
      let columns = [
         ("", CellForm::Text),
         ("Used", CellForm::Check),
         ("Limit (0: none)", CellForm::Edit),
         ("All", CellForm::Check),
         ("From", CellForm::Text),
      ];
      let shown = |kind: &str| {
         let source = source_of(method, kind);
         let role = source.role.unwrap_or(ANY_INPUT.to_string());
         let from = if source.is_there {
            cell_choice(&role, with_any(record_roles(method)))
         } else {
            CellForm::Text
         };
         Row::new(
            kind,
            [
               kind.to_string(),
               source.is_used.to_string(),
               source.limit.to_string(),
               source.takes_all.to_string(),
               role,
            ],
         )
         .with_cell_form(FROM_COLUMN, from)
      };
      tab(
         MOVES_PAGE,
         "Moves",
         vec![
            choice_of(MOVE_CHOOSER, "Chooser", chooser, CHOOSERS),
            Element::number(MOVE_LIMIT, "Limit", limit, 0, MAX_MOVE_LIMIT).lowest_as("move slots"),
            Element::check(
               MOVE_FILL,
               "The result's own moves fill the slots left",
               part("fill").is_none_or(Json::is_true),
            ),
            Element::check(
               MOVE_PUSH,
               "Learn the chosen moves after the result's own (push the first out when full)",
               part("push").is_some_and(Json::is_true),
            ),
            Element::text(
               "moves.title",
               "Sources, in order (candidates gathered for the chooser)",
            ),
            Element::table(
               SOURCES,
               &self.source,
               columns,
               MOVE_SOURCES.into_iter().map(shown).collect(),
            )
            .growing(),
         ],
      )
   }

   fn set_moves(&mut self, settings: &MoveSettings<'_>) {
      self.change(super::SET_LABEL, |project, name| {
         project.set_combine_moves(name, settings)
      });
   }

   fn edit_source(&mut self, kind: &str, column: usize, text: &str) {
      let Some((method, _)) = &self.method else {
         return;
      };
      let now = source_of(method, kind);
      let mut source = now.clone();
      self.desk.touch();

      match column {
         USED_COLUMN => source.is_used = text == "true",
         LIMIT_COLUMN => source.limit = text.parse().ok().filter(|limit| *limit >= 0).unwrap_or_default(),
         ALL_COLUMN => source.takes_all = text == "true",
         // Only a source there is reads one input.
         FROM_COLUMN if now.is_there => source.role = input_of(text).map(str::to_string),
         _ => return,
      }

      if source == now {
         return;
      }

      if source.is_used {
         let settings = SourceSettings {
            is_on: true,
            limit: source.limit,
            takes_all: source.takes_all,
            role: source.role.as_deref(),
         };
         self.change("Combination source", |project, name| {
            project.set_combine_source(name, kind, &settings)
         });
      } else if now.is_there {
         self.change("Combination source", |project, name| {
            project.remove_combine_source(name, kind)
         });
      }
   }

   // -- lists --------------------------------------------------------------------------------------------------------

   fn lists_page(&self, method: &Json) -> Element {
      let lists = lists_of(method);
      let shown = |list: &&Json| Row::new(text_of(list, ROLE_KEY), [list_text(list)]);
      let rows = lists.iter().map(shown).collect();
      let chosen = self.list_role.clone().unwrap_or_default();
      let own = lists
         .iter()
         .find(|list| text_of(list, ROLE_KEY) == chosen)
         .copied();
      let mut buttons = vec![Element::button(
         ADD_LIST,
         "Add...",
         "Another list the creatures store",
      )];
      buttons.extend(list_buttons(
         "list",
         "The result keeps its own entries",
         lists.len(),
         own.is_some(),
      ));
      let mut elements = vec![
         Element::rows(LISTS, chosen, rows).growing(),
         row("list.buttons", buttons),
      ];
      elements.extend(self.list_form(method, own));
      tab(LISTS_PAGE, "Other lists", elements)
   }

   fn list_form(&self, method: &Json, list: Option<&Json>) -> Vec<Element> {
      let is_there = list.is_some();
      let part = |key: &str| list.and_then(|list| list.get(key));
      let text = |key: &str, usual: &str| part(key).map_or(usual.to_string(), crate::json::plain);
      let role = text(ROLE_KEY, "");
      let [values, places] = LIST_ENTRIES;
      // The places of a role with one for each stat are its stats: there is nothing to say.
      let (held, usual) = if is_per_stat(&role) {
         (&LIST_ENTRIES[1..], places)
      } else {
         (&LIST_ENTRIES[..], values)
      };
      let entries = text("entries", usual);
      let amounts = amount_roles(&self.list_roles, &role);
      let can_have_amounts = is_there && !amounts.is_empty() && entries == values;
      let amounts = std::iter::once(NONE_TEXT.to_string()).chain(amounts);
      let limit = part("limit").and_then(Json::as_integer).unwrap_or_default();
      let most = self.list_roles.get(&role).copied().unwrap_or(limit);
      let parts = ENTRY_PARTS.map(|part| format!("{ENTRY}.{part}")).join(", ");
      let words: Vec<&str> = LIST_NAMES.into_iter().filter(|word| *word != OWN_NAMES).collect();
      let id = |key: &str| format!("{PART_PREFIX}{key}");
      let elements = [
         choice_of(&id("entries"), "Holds", &entries, held.iter().copied())
            .with_tip("values: a list of values, 0 is an empty one; places: one amount per place"),
         choice_of(
            &id("amounts"),
            "Amounts beside",
            &text("amounts", NONE_TEXT),
            amounts,
         )
         .when(can_have_amounts),
         choice_of(
            &id(FROM_KEY),
            "From",
            &text(FROM_KEY, ANY_INPUT),
            with_any(record_roles(method)),
         ),
         choice_of(&id("chooser"), "Chooser", &text("chooser", CHOOSERS[0]), CHOOSERS),
         Element::number(id("limit"), "Limit", limit, 0, most.max(limit)).lowest_as("as many as fit"),
         Element::check(
            id("fill"),
            "The result's own entries stay in the room left",
            part("fill").is_none_or(Json::is_true),
         ),
         Element::line(id("amount"), "Amount", text("amount", ""))
            .with_hint("(entry.best) e.g. (entry.sum + result.level) / 2")
            .with_tip(format!(
               "Reads {parts} besides the inputs and the result; 0 or \
             less leaves a value out"
            )),
         Element::line(id("names"), "Names", names_text(part("names")))
            .with_hint(format!("{}, or names, comma separated", words.join(", "))),
      ];
      let usable = |element: Element| {
         let is_usable = element.enabled && is_there;
         element.when(is_usable)
      };
      elements.map(usable).into_iter().collect()
   }

   fn set_list_part(&mut self, part: &str, input: &Input) {
      let text = input.text().unwrap_or_default().trim();
      let value = match part {
         "amounts" => chosen(text).map(Json::from),
         FROM_KEY => input_of(text).map(Json::from),
         "limit" => input.number().map(Json::from),
         "fill" => Some(input.flag().into()),
         "names" => parse_names(text),
         _ => Some(text.into()),
      };
      self.change_list("Combination list", |project, name, role| {
         project.set_combine_list(name, role, vec![(part, value)])
      });
   }

   fn change_list(
      &mut self,
      label: &str,
      change: impl FnOnce(&crate::battle::BattleProject, &str, &str) -> crate::Outcome<()>,
   ) {
      if let Some(role) = self.list_role.clone() {
         self.change(label, |project, name| change(project, name, &role));
      }
   }

   fn ask_for_list(&mut self) {
      let lists = self.method.iter().flat_map(|(method, _)| lists_of(method));
      let used: Vec<String> = lists
         .flat_map(|list| [ROLE_KEY, "amounts"].map(|key| text_of(list, key)))
         .collect();
      let roles = self.list_roles.keys().filter(|role| !used.contains(role));
      let roles: Vec<String> = roles.cloned().collect();
      self
         .desk
         .ask_choice(ADD_LIST, "Add list", "What the creatures store:", &roles, false);
   }

   /// Takes the role of a new list. Tells whether it was one.
   pub(super) fn list_answer(&mut self, id: &str, answer: &Answer) -> bool {
      if id != ADD_LIST {
         return false;
      }

      let role = answer.value("name").unwrap_or_default().to_string();

      if !role.is_empty()
         && self.change("Add combination list", |project, name| {
            project.add_combine_list(name, &role, None)
         })
      {
         self.list_role = Some(role);
      }

      true
   }

   /// Takes a change of what the result inherits. Tells whether it was one.
   pub(super) fn inherited_input(&mut self, id: &str, input: &Input) -> bool {
      let text = input.text().unwrap_or_default();

      match (id, input) {
         (MOVE_CHOOSER, _) => self.set_moves(&MoveSettings {
            chooser: Some(text),
            ..MoveSettings::default()
         }),
         (MOVE_LIMIT, _) => self.set_moves(&MoveSettings {
            limit: input.number(),
            ..MoveSettings::default()
         }),
         (MOVE_FILL, _) => self.set_moves(&MoveSettings {
            fill: Some(input.flag()),
            ..MoveSettings::default()
         }),
         (MOVE_PUSH, _) => self.set_moves(&MoveSettings {
            push: Some(input.flag()),
            ..MoveSettings::default()
         }),
         (SOURCES, Input::EditCell(kind, column, text)) => self.edit_source(kind, *column, text.trim()),
         (SOURCES, _) => self.source = text.to_string(),
         (LISTS, Input::Value(role)) => self.list_role = Some(role.clone()),
         (ADD_LIST, _) => self.ask_for_list(),
         ("list.remove", _) => {
            self.change_list("Remove combination list", |project, name, role| {
               project.remove_combine_list(name, role)
            });
         }
         ("list.up" | "list.down", _) => {
            let distance = if id == "list.up" { -1 } else { 1 };
            self.change_list("Move combination list", |project, name, role| {
               project.move_combine_list(name, role, distance)
            });
         }
         _ => {
            let Some(part) = id.strip_prefix(PART_PREFIX) else {
               return false;
            };
            self.set_list_part(part, input);
         }
      }

      true
   }
}
