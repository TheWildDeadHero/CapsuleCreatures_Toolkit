//! The Habitat tab: where an entry lives by the world's encounter tables, the entry's own changes of that, the
//! world's maps tinted by it, the tiers of rarity, and the habitat by world, region and subregion.

use super::habitat_map::{HabitatMap, tier_color};
use super::source::{Part, Source, entry_rows, keep_or_first};
use super::tiers::Tiers;
use crate::bestiary::{Bestiary, HabitatRecord, HabitatView, ItemKind, OverrideChange, percent};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::studio::worlds::{LIST_WIDTH, choices};

const AREAS_NOTE: &str = "Areas: the methods and conditions the world's encounter tables give, the entry's override \
                          (add: gifts, events, roaming; take out), the result and each method's spawn-rarity tier \
                          and share";
const NO_FUNCTION: &str = "The bestiary declares no habitat function (Add habitat function above the tabs, or \
                           `bestiary PROJECT function add habitat`).";
const NO_LEVELS: &str =
   "The world has no worlds tree (World page > Regions), or the entry has no habitat to roll up.";
const MAP_NOTE: &str = "A map is tinted by the entry's most common tier among the areas it is in; the others are \
                        dimmed.";

/// The views, as the tabs call them.
const AREAS_VIEW: &str = "view.areas";
const MAP_VIEW: &str = "view.map";
const TIERS_VIEW: &str = "view.tiers";
const LEVELS_VIEW: &str = "view.levels";

/// What an entry does with an area: nothing, adds it, takes it out.
const NO_OVERRIDE: &str = "-";
const ADD: &str = "add";
const TAKE_OUT: &str = "take out";

/// The column of that choice.
const OVERRIDE_COLUMN: usize = 2;

/// The canvas's name.
pub const MAP: &str = "habitat_map";

/// The Habitat tab.
pub struct Habitat {
   chosen: String,
   view: String,
   tiers: Tiers,
   /// The maps.
   pub map: HabitatMap,
}

impl Default for Habitat {
   fn default() -> Self {
      Self {
         chosen: String::new(),
         view: AREAS_VIEW.to_string(),
         tiers: Tiers::default(),
         map: HabitatMap::default(),
      }
   }
}

/// A record as text: "meadow (walk: common; requires night)".
fn record_text(record: &HabitatRecord) -> String {
   let method = |(at, method): (usize, &String)| match record.tiers.get(at) {
      Some(tier) => format!("{method}: {tier}"),
      None => method.clone(),
   };
   let methods: Vec<String> = record.methods.iter().enumerate().map(method).collect();
   let how = if methods.is_empty() {
      "added".to_string()
   } else {
      methods.join(", ")
   };
   format!("{} ({how}{})", record.area, need_text(record))
}

fn need_text(record: &HabitatRecord) -> String {
   if record.conditions.is_empty() {
      String::new()
   } else {
      format!("; requires {}", record.conditions.join(", "))
   }
}

/// The tier and share by each method: "walk: common 100%".
fn rarity_text(record: &HabitatRecord) -> String {
   let method = |(at, (method, share)): (usize, (&String, _))| {
      let tier = record
         .tiers
         .get(at)
         .map(|tier| format!("{tier} "))
         .unwrap_or_default();
      format!("{method}: {tier}{}", percent(share))
   };
   let shares = record.methods.iter().zip(record.shares.iter().copied());
   shares.enumerate().map(method).collect::<Vec<_>>().join(", ")
}

/// The habitat the game reads, and its maps.
fn result_text(bestiary: &Bestiary, view: &HabitatView) -> String {
   if view.is_hidden {
      return "Habitat: hidden".to_string();
   }

   let records: Vec<String> = view.records.iter().map(record_text).collect();
   let mut maps: Vec<String> = Vec::new();

   for area in bestiary.names(ItemKind::Area) {
      if view.records.iter().any(|record| record.area == area) {
         let own = bestiary.area_maps(&area).unwrap_or_default();
         let new: Vec<String> = own.into_iter().filter(|map| !maps.contains(map)).collect();
         maps.extend(new);
      }
   }

   let shown = if records.is_empty() {
      "none".to_string()
   } else {
      records.join(", ")
   };
   let maps = if maps.is_empty() {
      String::new()
   } else {
      format!("\nMaps: {}", maps.join(", "))
   };
   format!("Habitat: {shown}{maps}")
}

impl Habitat {
   fn areas_view(&self, bestiary: &Bestiary, view: Option<&HabitatView>) -> Vec<Element> {
      let row = |area: String| {
         let view = view.cloned().unwrap_or_default();
         let computed = view.computed.iter().find(|record| record.area == area);
         let how = computed.map(|record| format!("{}{}", record.methods.join(", "), need_text(record)));
         let own = if view.added.contains(&area) {
            ADD
         } else if view.removed.contains(&area) {
            TAKE_OUT
         } else {
            NO_OVERRIDE
         };
         let is_in = view.records.iter().any(|record| record.area == area);
         let cells = [
            area.clone(),
            how.unwrap_or_default(),
            own.to_string(),
            if is_in { "yes" } else { "" }.to_string(),
            computed.map(rarity_text).unwrap_or_default(),
         ];
         Row::new(area, cells)
      };
      let areas = if view.is_some() {
         bestiary.names(ItemKind::Area)
      } else {
         Vec::new()
      };
      let columns = [
         ("Area", CellForm::Text),
         ("Computed from the tables", CellForm::Text),
         (
            "Override",
            CellForm::Choice(choices([NO_OVERRIDE, ADD, TAKE_OUT])),
         ),
         ("In the habitat", CellForm::Text),
         ("Rarity", CellForm::Text),
      ];
      let hidden = Element::check(
         "hidden",
         "Hidden (the game shows the habitat as unknown)",
         view.is_some_and(|view| view.is_hidden),
      );
      vec![
         Element::note("areas_note", AREAS_NOTE),
         Element::table("areas", "", columns, areas.into_iter().map(row).collect()).growing(),
         hidden.when(view.is_some()),
         Element::text(
            "result",
            view.map(|view| result_text(bestiary, view)).unwrap_or_default(),
         ),
      ]
   }

   fn map_view(&self, bestiary: &Bestiary, view: Option<&HabitatView>) -> Vec<Element> {
      let tiers = bestiary.tier_names();
      let listed = if tiers.is_empty() {
         "in the habitat"
      } else {
         "in the habitat, no tier (added)"
      };
      let mut colors: Vec<Row> = tiers
         .iter()
         .enumerate()
         .map(|(at, tier)| Row::new(tier, [tier]).colored(tier_color(Some(at))))
         .collect();
      colors.push(Row::new("", [listed]).colored(tier_color(None)));
      let hidden = if view.is_some_and(|view| view.is_hidden) {
         "The habitat is hidden: no map is tinted. "
      } else {
         ""
      };
      vec![
         Element::new(Kind::Canvas, MAP, "").growing(),
         self.hovered(),
         Element::rows("legend", "", colors),
         Element::note("map_note", format!("{hidden}{MAP_NOTE}")),
      ]
   }

   /// What is under the pointer on the map.
   pub fn hovered(&self) -> Element {
      Element::text("hovered", self.map.hovered())
   }

   fn levels_view(&self, bestiary: &Bestiary, view: Option<&HabitatView>) -> Vec<Element> {
      let levels = view
         .and_then(|_| bestiary.habitat_levels(&self.chosen).ok())
         .unwrap_or_default();
      let row = |(at, level): (usize, &crate::bestiary::HabitatLevel)| {
         let home = if level.is_home { "yes" } else { "" };
         let cells = [
            level.kind.text().to_string(),
            level.name.clone(),
            home.to_string(),
            level.areas.join(", "),
         ];
         Row::new(at.to_string(), cells)
      };
      let columns = ["Level", "Name", "Lives there", "Areas under it"].map(|title| (title, CellForm::Text));
      let note = if levels.is_empty() { NO_LEVELS } else { "" };
      vec![
         Element::table(
            "levels",
            "",
            columns,
            levels.iter().enumerate().map(row).collect(),
         )
         .growing(),
         Element::text("levels_note", note),
      ]
   }

   fn set_override(&self, source: &mut Source, area: &str, choice: &str) {
      let areas = [area.to_string()];
      let when = |is_wanted: bool| if is_wanted { &areas[..] } else { &[] };
      let change = OverrideChange {
         add: when(choice == ADD),
         remove: when(choice == TAKE_OUT),
         clear: when(choice == NO_OVERRIDE),
         hide: None,
      };
      self.change(source, "Habitat override", change);
   }

   fn change(&self, source: &mut Source, action: &str, change: OverrideChange<'_>) {
      if self.chosen.is_empty() {
         source.explain(action, "entry");
         return;
      }

      source.run(&format!("{} habitat", self.chosen), |bestiary| {
         bestiary.set_override(&self.chosen, change)
      });
   }

   /// Whether the maps show and some are not drawn yet.
   pub fn is_moving(&self) -> bool {
      self.view == MAP_VIEW && self.map.is_waiting()
   }
}

impl Part for Habitat {
   fn id(&self) -> &'static str {
      "habitat"
   }

   fn title(&self) -> &'static str {
      "Habitat"
   }

   fn form(&self, _source: &Source, bestiary: &Bestiary) -> Element {
      let has_function = bestiary.habitat_name().is_some();
      let view = if has_function && !self.chosen.is_empty() {
         bestiary.habitat(&self.chosen).ok().flatten()
      } else {
         None
      };
      let note = match &view {
         _ if self.chosen.is_empty() => String::new(),
         _ if !has_function => NO_FUNCTION.to_string(),
         None => format!("Not computed: {}", bestiary.error().unwrap_or_default()),
         Some(_) => String::new(),
      };
      let show = |id: &str, title: &str| {
         let inside = match id {
            _ if id != self.view => Vec::new(),
            AREAS_VIEW => self.areas_view(bestiary, view.as_ref()),
            MAP_VIEW => self.map_view(bestiary, view.as_ref()),
            TIERS_VIEW => self.tiers.form(bestiary),
            _ => self.levels_view(bestiary, view.as_ref()),
         };
         let mut shown = Element::group(Kind::Column, id, inside).growing();
         shown.label = title.to_string();
         shown
      };
      let views = [
         (AREAS_VIEW, "Areas"),
         (MAP_VIEW, "Map"),
         (TIERS_VIEW, "Tiers"),
         (LEVELS_VIEW, "By level"),
      ];
      let views = Element::group(
         Kind::Tabs,
         "views",
         views.map(|(id, title)| show(id, title)).to_vec(),
      )
      .with_value(&self.view)
      .growing();
      let list = vec![
         Element::text("entries_label", "Entries"),
         entry_rows("habitat_entries", &self.chosen, bestiary),
      ];
      Element::group(
         Kind::Split,
         "habitat_page",
         vec![
            Element::group(Kind::Column, "habitat_list", list).wide(LIST_WIDTH),
            Element::group(
               Kind::Column,
               "habitat_detail",
               vec![views, Element::text("note", note)],
            )
            .growing(),
         ],
      )
   }

   fn input(&mut self, source: &mut Source, id: &str, input: Input) {
      match (id, &input) {
         ("habitat_entries", Input::Value(key)) => self.chosen.clone_from(key),
         ("views", Input::Value(view)) => self.view.clone_from(view),
         ("areas", Input::EditCell(area, OVERRIDE_COLUMN, choice)) => self.set_override(source, area, choice),
         ("hidden", _) => {
            let change = OverrideChange {
               hide: Some(input.flag()),
               ..OverrideChange::default()
            };
            self.change(source, "Hidden habitat", change);
         }
         _ => self.tiers.input(source, id, &input),
      }
   }

   fn answer(&mut self, source: &mut Source, id: &str, answer: &Answer) {
      self.tiers.answer(source, id, answer);
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      keep_or_first(&mut self.chosen, &bestiary.entry_keys());
      self.tiers.refresh(bestiary);

      if self.view == MAP_VIEW {
         let tints = bestiary.map_tints(&self.chosen).unwrap_or_default();
         self.map.show(bestiary, tints, bestiary.tier_names());
      }
   }
}
