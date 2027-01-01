//! The Entries tab: a row for each entry and a column for each parameter, and the chosen entry's values each with the
//! control of its kind.

use super::source::{Part, Source, keep_or_first, text_of};
use crate::bestiary::{Bestiary, EntryChange, ItemKind, NONE_TEXT, format_value, parse_value};
use crate::compilers::bestiary::parameters::Parameter;
use crate::json::Json;
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::studio::worlds::{LIST_WIDTH, buttons, choice_of, choices};

const NOTE: &str = "Double-click a cell to edit it. A value in brackets is the parameter's default; save parameters \
                    get their values from play";
const SAVE_NOTE: &str = "values come from play; a new game starts at the default";
const KEY_TIP: &str = "Rename: its dexes and values follow";
const LIST_TIP: &str = "Items separated by commas (a list of flags: a+b, c)";
const FLAGS_TIP: &str = "The flags that are set, separated by commas; - for none";

/// The columns before the parameters.
const KEY_COLUMN: usize = 1;
const SPECIES_COLUMN: usize = 2;
const FIRST_PARAMETER: usize = 3;

/// The question for a new entry.
const ADD: &str = "entry.add";

/// Before a parameter's name in the names of its controls.
const VALUE: &str = "value:";
const CLEAR: &str = "clear:";
const FLAG: &str = "flag:";

/// Between a parameter's name and a flag's; no name holds it.
const FLAG_MARK: char = '\u{1F}';

/// What the number controls can show.
const LOWEST: i64 = i32::MIN as i64;
const HIGHEST: i64 = i32::MAX as i64;

/// The Entries tab.
#[derive(Default)]
pub struct Entries {
   chosen: String,
}

fn is_saved(parameter: &Json) -> bool {
   parameter.text("storage") == Some("save")
}

fn names_of(parameter: &Json, key: &str) -> Vec<String> {
   let names = parameter.entries(key).iter();
   names.map(crate::json::plain).collect()
}

/// What a species or area can be chosen from.
fn options_of(kind: &str, source: &Source, bestiary: &Bestiary) -> Vec<String> {
   let names = if kind == "species" {
      source.species().to_vec()
   } else {
      bestiary.names(ItemKind::Area)
   };
   std::iter::once(NONE_TEXT.to_string()).chain(names).collect()
}

/// How the cells of a parameter's column are changed. The default, in brackets, is an option of its own: choosing it
/// clears the value.
fn cell_form(parameter: &Json, source: &Source, bestiary: &Bestiary) -> CellForm {
   let kind = parameter.text("kind").unwrap_or_default();

   if is_saved(parameter) {
      return CellForm::Text;
   }

   let mut options = match kind {
      "choice" => names_of(parameter, "choices"),
      "species" | "area" => options_of(kind, source, bestiary),
      _ => return CellForm::Edit,
   };
   let default = parameter.given("default");
   options.extend(default.map(|value| format!("({})", format_value(parameter, Some(value)))));
   CellForm::Choice(choices(options))
}

impl Entries {
   fn table(&self, source: &Source, bestiary: &Bestiary, parameters: &[Json]) -> Element {
      let species = std::iter::once(NONE_TEXT).chain(source.species().iter().map(String::as_str));
      let mut columns = vec![
         ("#".to_string(), CellForm::Text),
         ("Key".to_string(), CellForm::Edit),
         ("Species".to_string(), CellForm::Choice(choices(species))),
      ];
      columns.extend(parameters.iter().map(|parameter| {
         let title = format!("{} ({})", text_of(parameter, "name"), text_of(parameter, "kind"));
         (title, cell_form(parameter, source, bestiary))
      }));
      let row = |(number, entry): (usize, &Json)| {
         let key = text_of(entry, "key");
         let species = text_of(entry, "species");
         let species = if species.is_empty() {
            NONE_TEXT.to_string()
         } else {
            species
         };
         let values = bestiary.shown_values(&key, parameters);
         let mut cells = vec![number.to_string(), key.clone(), species];
         cells.extend(values.into_iter().zip(parameters).map(|(value, parameter)| {
            if is_saved(parameter) {
               format!("(save) {value}").trim_end().to_string()
            } else {
               value
            }
         }));
         let saved = parameters.iter().enumerate().filter(|(_, own)| is_saved(own));
         saved.fold(
            Row::new(key, cells).with_cell_tip(KEY_COLUMN, KEY_TIP),
            |row, (at, _)| row.with_cell_tip(FIRST_PARAMETER + at, SAVE_NOTE),
         )
      };
      let entries = bestiary.items(ItemKind::Entry);
      let rows = (1..).zip(&entries).map(row).collect();
      Element::table("entries", &self.chosen, columns, rows)
         .with_tip(NOTE)
         .growing()
   }

   /// The control for the chosen entry's value of a parameter.
   fn field(
      &self,
      parameter: &Json,
      compiled: Option<&Parameter>,
      source: &Source,
      bestiary: &Bestiary,
   ) -> Vec<Element> {
      let name = text_of(parameter, "name");
      let kind = parameter.text("kind").unwrap_or_default();
      let given = bestiary.value(&self.chosen, &name);
      let value = given.as_ref().or_else(|| parameter.given("default"));
      let shown = format_value(parameter, value);
      let id = format!("{VALUE}{name}");

      if is_saved(parameter) {
         let text = format!(
            "{name}: {}",
            bestiary.shown_values(&self.chosen, std::slice::from_ref(parameter))[0]
         );
         return vec![Element::text(id, text).with_tip(SAVE_NOTE)];
      }

      let mut elements = match kind {
         "number" => {
            let range = |key: &str, compiled: Option<i64>, other: i64| {
               let given = parameter.get(key).and_then(Json::as_integer);
               compiled.or(given).unwrap_or(other).clamp(LOWEST, HIGHEST)
            };
            let lowest = range("min", compiled.map(|own| own.lowest), LOWEST);
            let highest = range("max", compiled.map(|own| own.highest), HIGHEST);
            let value = value.and_then(Json::as_integer).unwrap_or(lowest.max(0));
            vec![Element::number(id, &name, value, lowest, highest)]
         }
         "choice" => vec![choice_of(&id, &name, &shown, names_of(parameter, "choices"))],
         "species" | "area" => {
            let shown = if shown.is_empty() { NONE_TEXT } else { &shown };
            vec![choice_of(&id, &name, shown, options_of(kind, source, bestiary))]
         }
         "flags" => {
            let set: Vec<String> = value
               .and_then(Json::as_array)
               .map(|flags| flags.iter().map(crate::json::plain).collect())
               .unwrap_or_default();
            let flags = names_of(parameter, "flags").into_iter();
            std::iter::once(Element::text(format!("{FLAG}{name}"), &name))
               .chain(flags.map(|flag| {
                  let is_set = set.contains(&flag);
                  Element::check(format!("{FLAG}{name}{FLAG_MARK}{flag}"), flag, is_set)
               }))
               .collect()
         }
         "list" => vec![Element::line(id, &name, shown).with_tip(LIST_TIP)],
         _ => vec![Element::line(id, &name, shown)],
      };
      let clear = Element::button(
         format!("{CLEAR}{name}"),
         "Clear value",
         "The chosen entry takes the parameter's default",
      );
      elements.push(clear.when(given.is_some()));
      elements
   }

   fn fields(&self, source: &Source, bestiary: &Bestiary, parameters: &[Json]) -> Element {
      let compiled = bestiary.compile().ok();
      let mut rows = vec![Element::heading("entry", &self.chosen)];

      if parameters.is_empty() {
         rows.push(Element::note(
            "no_parameters",
            "The bestiary declares no parameters (Parameters tab).",
         ));
      }

      for parameter in parameters {
         let name = text_of(parameter, "name");
         let own = compiled
            .as_ref()
            .and_then(|made| made.parameters.iter().find(|own| own.name == name));
         rows.push(Element::group(
            Kind::Row,
            format!("row:{name}"),
            self.field(parameter, own, source, bestiary),
         ));
      }

      Element::group(Kind::Scroll, "values", rows).wide(LIST_WIDTH)
   }

   fn set(&self, source: &mut Source, entry: &str, parameter: &str, value: Option<&Json>) {
      source.run(&format!("{entry} {parameter}"), |bestiary| {
         bestiary.set_value(entry, parameter, value)
      });
   }

   /// Sets a value as it was typed or chosen. The default in brackets, as the table shows it, clears it.
   fn set_text(&self, source: &mut Source, entry: &str, parameter: &str, text: &str) {
      let Some(bestiary) = source.bestiary().cloned() else {
         return;
      };
      let Some(own) = source.typed(parameter, bestiary.item(ItemKind::Parameter, parameter)) else {
         return;
      };
      let own_value = bestiary.value(entry, parameter);
      let default = own
         .given("default")
         .map(|value| format!("({})", format_value(&own, Some(value))));

      if default.as_deref() == Some(text) {
         if own_value.is_some() {
            self.set(source, entry, parameter, None);
         }

         return;
      }

      let is_name = matches!(own.text("kind"), Some("species" | "area"));
      let value = if is_name && text == NONE_TEXT {
         None
      } else {
         let Some(value) = source.typed(parameter, parse_value(&own, text)) else {
            return;
         };
         Some(value)
      };

      if value.is_none() && own_value.is_none() {
         return;
      }

      self.set(source, entry, parameter, value.as_ref());
   }

   fn set_flag(&self, source: &mut Source, parameter: &str, flag: &str, is_set: bool) {
      let Some(bestiary) = source.bestiary().cloned() else {
         return;
      };
      let Ok(own) = bestiary.item(ItemKind::Parameter, parameter) else {
         return;
      };
      let value = bestiary.value(&self.chosen, parameter);
      let set = value.as_ref().or_else(|| own.given("default"));
      let is_on = |name: &String| {
         if name == flag {
            is_set
         } else {
            set.and_then(Json::as_array)
               .is_some_and(|set| set.iter().any(|own| own.as_text() == Some(name)))
         }
      };
      let flags = names_of(&own, "flags").into_iter().filter(is_on);
      let value = Json::array(flags.map(Json::from));
      self.set(source, &self.chosen, parameter, Some(&value));
   }

   fn edit_cell(&mut self, source: &mut Source, entry: &str, column: usize, text: &str) {
      match column {
         KEY_COLUMN if text != entry => {
            let change = EntryChange {
               key: Some(text.to_string()),
               ..EntryChange::default()
            };
            let renamed = source.run("Rename entry", |bestiary| bestiary.set_entry(entry, &change));

            if renamed.is_some() && self.chosen == entry {
               self.chosen = crate::python_text::stripped(text).to_string();
            }
         }
         SPECIES_COLUMN => {
            let clears = text == NONE_TEXT;
            let change = EntryChange {
               species: (!clears).then(|| text.to_string()),
               clears_species: clears,
               key: None,
            };
            source.run("Entry species", |bestiary| bestiary.set_entry(entry, &change));
         }
         _ => {
            let parameters = source
               .bestiary()
               .map(|bestiary| bestiary.items(ItemKind::Parameter))
               .unwrap_or_default();
            let parameter = column
               .checked_sub(FIRST_PARAMETER)
               .and_then(|at| parameters.get(at));

            if let Some(parameter) = parameter {
               self.set_text(source, entry, &text_of(parameter, "name"), text);
            }
         }
      }
   }

   fn on_chosen(
      &self,
      source: &mut Source,
      action: &str,
      change: impl FnOnce(&Bestiary, &str) -> crate::error::Outcome<()>,
   ) {
      if self.chosen.is_empty() {
         source.explain(action, "entry");
      } else {
         source.run(action, |bestiary| change(bestiary, &self.chosen));
      }
   }
}

impl Part for Entries {
   fn id(&self) -> &'static str {
      "entries"
   }

   fn title(&self) -> &'static str {
      "Entries"
   }

   fn form(&self, source: &Source, bestiary: &Bestiary) -> Element {
      let parameters = bestiary.items(ItemKind::Parameter);
      let row = buttons(
         "entry_buttons",
         [
            ("add", "Add entry", "A new entry after the chosen one"),
            ("remove", "Remove", "Its values and its places in the dexes go"),
            ("up", "Up", "Its number in the bestiary's order"),
            ("down", "Down", ""),
            (
               "fill",
               "Fill from species",
               "An entry for every species of the battle data no entry has",
            ),
         ],
      );
      let table = Element::group(
         Kind::Column,
         "entry_list",
         vec![
            Element::note("note", format!("{NOTE}. {FLAGS_TIP}.")),
            self.table(source, bestiary, &parameters),
            row,
         ],
      )
      .growing();
      let mut panes = vec![table];

      if !self.chosen.is_empty() {
         panes.push(self.fields(source, bestiary, &parameters));
      }

      Element::group(Kind::Split, "entries_page", panes)
   }

   fn input(&mut self, source: &mut Source, id: &str, input: Input) {
      match (id, &input) {
         ("entries", Input::Value(key)) => self.chosen.clone_from(key),
         ("entries", Input::EditCell(key, column, text)) => self.edit_cell(source, key, *column, text),
         ("add", _) => source
            .desk
            .ask_name(ADD, "Add entry", "Key of the new entry:", ""),
         ("remove", _) => self.on_chosen(source, "Remove entry", |bestiary, key| bestiary.remove_entry(key)),
         ("up" | "down", _) => {
            let by = if id == "up" { -1 } else { 1 };
            self.on_chosen(source, "Move entry", |bestiary, key| {
               bestiary.move_entry(key, by).map(drop)
            });
         }
         ("fill", _) => {
            source.run("Fill entries", Bestiary::fill_entries);
         }
         _ => {
            if let Some(parameter) = id.strip_prefix(CLEAR) {
               self.set(source, &self.chosen, parameter, None);
            } else if let Some((parameter, flag)) =
               id.strip_prefix(FLAG).and_then(|id| id.split_once(FLAG_MARK))
            {
               self.set_flag(source, parameter, flag, input.flag());
            } else if let (Some(parameter), Some(text)) = (id.strip_prefix(VALUE), input.text()) {
               self.set_text(source, &self.chosen, parameter, text);
            }
         }
      }
   }

   fn answer(&mut self, source: &mut Source, id: &str, answer: &Answer) {
      let Some(key) = answer.name("name").filter(|_| id == ADD) else {
         return;
      };
      let keys = source.bestiary().map(|own| own.entry_keys()).unwrap_or_default();
      let after = keys.iter().position(|own| *own == self.chosen);
      let at = after.map(|at| at as i64 + 1);

      if source
         .run("Add entry", |bestiary| bestiary.add_entry(key, None, at))
         .is_some()
      {
         self.chosen = key.to_string();
      }
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      keep_or_first(&mut self.chosen, &bestiary.entry_keys());
   }
}
