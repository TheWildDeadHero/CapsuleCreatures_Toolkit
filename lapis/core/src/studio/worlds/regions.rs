//! The Regions tab: the world's worlds, regions and subregions with their maps, and the rules each level gives its
//! maps. A chosen map shows what it resolves to and where each value comes from.

use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, choice_of};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{self, Json, python_line};
use crate::python_text::stripped;
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::worlds::World;
use crate::worlds::regions::{self, LevelKind, LevelNode, RuleRow};

/// What a value nothing gives shows.
const UNSET: &str = "-";

/// Width the tree starts with, in pixels.
const TREE_WIDTH: i32 = 380;

/// Between a node's kind and its name in a row's key; no name holds it.
const KIND_MARK: char = '\u{1F}';

/// The kind of a map's row.
const MAP: &str = "map";

/// Starts the id of the question for a new level's name; the level's kind follows.
const ADD_PREFIX: &str = "add_";

/// The question for a level's new name.
const RENAME: &str = "rename";

const NOTE: &str = "Every map is in one subregion; a subregion's rules apply to its maps unless a map sets its own, \
                    then the region's, then the world's.";

const NO_TREE: &str = "This world has no worlds tree. Add a world, or build the tree from the map groups.";

const NOTHING_CHOSEN: &str = "Choose a level to see and set its rules, or a map to see what it resolves to.";

const NO_MAP_CHOSEN: &str =
   "Choose a map to give it its own flight menu scope, warp transition or fade rules.";

const COLUMNS: [&str; 4] = ["Group", "Rule", "Value", "From"];

const ADVANCED_COLUMNS: [&str; 3] = ["Rule", "Value", "From"];

/// A row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
   Level(LevelKind, String),
   Map(String),
}

impl Node {
   fn of_key(key: &str) -> Option<Self> {
      let (kind, name) = key.split_once(KIND_MARK)?;

      if kind == MAP {
         return Some(Self::Map(name.to_string()));
      }

      LevelKind::named(kind).map(|kind| Self::Level(kind, name.to_string()))
   }

   fn of(node: &LevelNode) -> Self {
      match node.kind {
         Some(kind) => Self::Level(kind, node.name.clone()),
         None => Self::Map(node.name.clone()),
      }
   }

   fn key(&self) -> String {
      match self {
         Self::Level(kind, name) => format!("{}{KIND_MARK}{name}", kind.text()),
         Self::Map(name) => format!("{MAP}{KIND_MARK}{name}"),
      }
   }

   fn level(&self) -> Option<(LevelKind, &str)> {
      match self {
         Self::Level(kind, name) => Some((*kind, name)),
         Self::Map(_) => None,
      }
   }

   fn map(&self) -> Option<&str> {
      match self {
         Self::Map(name) => Some(name),
         Self::Level(..) => None,
      }
   }
}

/// A value being typed for the chosen rule of a table.
#[derive(Clone, Debug, Default)]
struct RuleField {
   rule: Option<String>,
   text: String,
}

/// The Regions tab.
pub struct RegionsPanel {
   desk: Desk,
   chosen: Option<Node>,
   /// The rule chosen in the table, and the level's own value being typed.
   rule: RuleField,
   /// The rule chosen in the map's table, and the map's own value being typed.
   map_rule: RuleField,
   /// The name a player sees, being typed.
   label: String,
   /// The subregion the chosen map moves to.
   target: String,
   is_advanced_open: bool,
   heading: String,
   rows: Vec<RuleRow>,
   map_rows: Vec<RuleRow>,
   problem: String,
   /// The world's revision and the row everything shown was read at.
   seen: Option<(u64, Option<Node>)>,
}

impl RegionsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         chosen: None,
         rule: RuleField::default(),
         map_rule: RuleField::default(),
         label: String::new(),
         target: String::new(),
         is_advanced_open: false,
         heading: String::new(),
         rows: Vec::new(),
         map_rows: Vec::new(),
         problem: String::new(),
         seen: None,
      }
   }

   fn world_file(&self) -> DocumentRef {
      self.desk.world.file().clone()
   }

   /// Grows with every change of the world's files.
   fn world_revision(&self) -> u64 {
      let documents = self.desk.world.documents();
      documents.iter().map(|document| document.edits()).sum()
   }

   fn choose(&mut self, node: Option<Node>) {
      if self.chosen != node {
         self.chosen = node;
         self.rule = RuleField::default();
         self.map_rule = RuleField::default();
      }

      self.seen = None;
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   /// Reads the rules of the chosen row again.
   fn read(&mut self) {
      self.rows.clear();
      self.map_rows.clear();
      self.problem.clear();
      let file = self.world_file();
      let world = file.data();
      let level = self.chosen.as_ref().and_then(Node::level);
      let found = level.and_then(|(kind, name)| regions::find(&world, kind, name));
      self.label = found.and_then(regions::label_of).unwrap_or_default().to_string();

      if !regions::has_tree(&world) {
         self.heading = NO_TREE.to_string();
         return;
      }

      match self.chosen.clone() {
         None => self.heading = NOTHING_CHOSEN.to_string(),
         Some(Node::Map(map)) => {
            let [outer, region, subregion] =
               regions::chain(&world, &map).unwrap_or_else(|| [UNSET; 3].map(str::to_string));
            self.heading = format!(
               "Map {map} ({outer} / {region} / {subregion}): every value it resolves to and where it comes from \
                (set a map's own values on its Field tab; its own flight menu, transition and fade rules under \
                Advanced configuration)."
            );

            match self.desk.world.explain_rules() {
               Ok(maps) => {
                  let rows = regions::map_rows(maps.as_ref().and_then(|maps| maps.get(&map)));
                  (self.map_rows, self.rows) = rows.into_iter().partition(|row| row.rule.is_advanced());
               }
               Err(refused) => self.problem = refused.message().to_string(),
            }
         }
         Some(Node::Level(kind, name)) => {
            let word = kind.text();
            let (first, rest) = word.split_at(1);
            self.heading = format!(
               "{}{rest} {name}: its rules (\"here\") and those it inherits.",
               first.to_uppercase()
            );

            match regions::level_rows(&world, kind, &name) {
               Ok(rows) => self.rows = rows,
               Err(refused) => self.problem = refused.message().to_string(),
            }
         }
      }

      if self.chosen.is_some()
         && let Err(refused) = self.desk.world.validate()
      {
         self.problem = refused.message().to_string();
      }
   }

   /// The chosen level's own value of a rule, as text to change.
   fn own_value(&self, key: &str) -> String {
      let file = self.world_file();
      let world = file.data();
      let level = self.chosen.as_ref().and_then(Node::level);
      level
         .and_then(|(kind, name)| regions::find(&world, kind, name))
         .and_then(|level| regions::rule_of(level, key))
         .map(python_line)
         .unwrap_or_default()
   }

   /// The chosen map's own value of a rule, as text to change.
   fn own_map_value(&self, key: &str) -> String {
      let map = self.chosen.as_ref().and_then(Node::map);
      let document = map.and_then(|name| self.desk.world.map(name).ok());
      document
         .and_then(|map| regions::own_rule(&map.data(), key).map(python_line))
         .unwrap_or_default()
   }

   /// Follows the world: the texts being typed start over with the values there are now.
   fn read_values(&mut self) {
      if let Some(key) = self.rule.rule.clone() {
         self.rule.text = self.own_value(&key);
      }

      if let Some(key) = self.map_rule.rule.clone() {
         self.map_rule.text = self.own_map_value(&key);
      }
   }

   fn tree(&self) -> Element {
      fn add(nodes: &[LevelNode], depth: usize, rows: &mut Vec<Row>) {
         for node in nodes {
            let key = Node::of(node).key();
            let row = match node.kind {
               Some(kind) => Row::new(key, [format!("{} {}", kind.text(), node.name)])
                  .grouping(!node.children.is_empty()),
               None => Row::new(key, [node.name.clone()]),
            };
            rows.push(row.below(depth));
            add(&node.children, depth + 1, rows);
         }
      }

      let file = self.world_file();
      let world = file.data();
      let mut rows = Vec::new();

      if regions::has_tree(&world) {
         let nodes = regions::map_tree(&world, &self.desk.world.map_names());
         add(&nodes, 0, &mut rows);
      }

      let chosen = self.chosen.as_ref().map(Node::key).unwrap_or_default();
      let columns = [("Worlds, regions, subregions and maps", Default::default())];
      let targets = regions::level_names(&world, LevelKind::Subregion);
      Element::group(
         Kind::Column,
         "tree_pane",
         vec![
            Element::text("note", NOTE),
            Element::table("tree", chosen, columns, rows).growing(),
            buttons(
               "level_buttons",
               [
                  ("add_world", "Add world", "Add a world to the tree"),
                  (
                     "add_region",
                     "Add region",
                     "Add a region to the chosen world (or the chosen level's world)",
                  ),
                  (
                     "add_subregion",
                     "Add subregion",
                     "Add a subregion to the chosen region (or the chosen level's region)",
                  ),
               ],
            ),
            buttons(
               "edit_buttons",
               [
                  (RENAME, "Rename...", "Rename the chosen level"),
                  (
                     "remove",
                     "Remove",
                     "Remove the chosen level (it must hold no map)",
                  ),
                  (
                     "from_groups",
                     "From map groups",
                     "Build the tree from the world's map groups (one world; a region per top-level group)",
                  ),
               ],
            ),
            Element::group(
               Kind::Row,
               "move_row",
               vec![
                  choice_of("target", "Move map to", &self.target, targets)
                     .with_tip("The subregion the chosen map moves to"),
                  Element::button("move", "Move", "Put the chosen map into that subregion"),
               ],
            ),
         ],
      )
      .wide(TREE_WIDTH)
   }

   fn rules(&self) -> Element {
      let row = |row: &RuleRow| {
         let value = row.shown().unwrap_or_else(|| UNSET.to_string());
         Row::new(
            row.rule.key,
            [
               row.rule.group.to_string(),
               row.rule.key.to_string(),
               value,
               row.source.clone(),
            ],
         )
      };
      let rows = self.rows.iter().map(row).collect();
      let is_level = self.chosen.as_ref().is_some_and(|node| node.level().is_some());
      let has_rule = is_level && self.rule.rule.is_some();
      let columns = COLUMNS.map(|title| (title, Default::default()));
      let chosen = self.rule.rule.clone().unwrap_or_default();
      Element::group(
         Kind::Column,
         "rules_pane",
         vec![
            Element::text("heading", &self.heading),
            Element::table("rules", chosen, columns, rows).growing(),
            Element::group(
               Kind::Row,
               "value_row",
               vec![
                  Element::line("value", "Value here", &self.rule.text)
                     .with_tip(r#"JSON: true, 2, "cave", ["dark"], {"replace": []}; a bare word is a name"#)
                     .when(has_rule)
                     .growing(),
                  Element::button("set_rule", "Set", "Give the chosen level this value of the rule"),
                  Element::button("clear_rule", "Clear", "The chosen level gives no value of the rule"),
               ],
            ),
            Element::group(
               Kind::Row,
               "label_row",
               vec![
                  Element::line("label", "Shown name", &self.label)
                     .with_tip(
                        "The name a player sees (empty: none); a repeat within a kind needs the advanced setting \
                         below",
                     )
                     .when(is_level)
                     .growing(),
                  Element::button("set_label", "Set name", "Give the chosen level this shown name"),
               ],
            ),
            self.advanced(),
            Element::problem("problem", &self.problem),
         ],
      )
      .growing()
   }

   fn advanced(&self) -> Element {
      let map = self.chosen.as_ref().and_then(Node::map);
      let heading = match map {
         Some(map) => format!(
            "Map {map}: the rules it may give itself as advanced configuration (its own value wins over its levels')."
         ),
         None => NO_MAP_CHOSEN.to_string(),
      };
      let row = |row: &RuleRow| {
         let value = row.shown().unwrap_or_else(|| UNSET.to_string());
         Row::new(
            row.rule.key,
            [row.rule.key.to_string(), value, row.source.clone()],
         )
      };
      let rows = self.map_rows.iter().map(row).collect();
      let chosen = self.map_rule.rule.clone().unwrap_or_default();
      let columns = ADVANCED_COLUMNS.map(|title| (title, Default::default()));
      Element::section(
         "advanced",
         "Advanced configuration",
         self.is_advanced_open,
         vec![
            Element::check(
               "duplicates",
               "Shown names may repeat (two locations, or two levels of a kind)",
               regions::duplicates_allowed(&self.world_file().data()),
            )
            .with_tip("Internal names always stay unique; this lets the names a player sees repeat"),
            Element::text("map_heading", heading),
            Element::table("map_rules", chosen, columns, rows).when(map.is_some()),
            Element::group(
               Kind::Row,
               "map_value_row",
               vec![
                  Element::line("map_value", "Map's own value", &self.map_rule.text)
                     .with_tip(
                        r#"JSON: "region", "white", [{"to": "cave", "out": "white"}]; a bare word is a name"#,
                     )
                     .when(self.map_rule.rule.is_some())
                     .growing(),
                  Element::button("set_map_rule", "Set", "Give the chosen map its own value"),
                  Element::button(
                     "clear_map_rule",
                     "Clear",
                     "The chosen map takes the value of its levels",
                  ),
               ],
            ),
         ],
      )
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// The chosen level, or a line that says there is none.
   fn level_for(&mut self, action: &str) -> Option<(LevelKind, String)> {
      let level = self.chosen.as_ref().and_then(Node::level);
      let level = level.map(|(kind, name)| (kind, name.to_string()));

      if level.is_none() {
         self.desk.explain(action, "level");
      }

      level
   }

   /// One change the world has to compile with: else it is taken back, and what is wrong is shown.
   fn checked(&mut self, label: &str, document: &DocumentRef, change: impl FnOnce(&mut Json) -> Outcome<()>) {
      let revision = document.revision();

      if self
         .desk
         .step(label, document, || document.edit(label, change))
         .is_none()
      {
         return;
      }

      let Err(refused) = self.desk.world.validate() else {
         return;
      };

      if document.revision() != revision {
         document.undo();
      }

      self.follow();
      self.problem = refused.message().to_string();
      self.desk.say(format!("{label}: {}", refused.message()));
   }

   fn set_label(&mut self) {
      if let Some((kind, name)) = self.level_for("Set name") {
         let label = self.label.clone();
         let file = self.world_file();
         self.checked("Set shown name", &file, |world| {
            regions::set_label(world, kind, &name, Some(&label))
         });
      }
   }

   fn set_duplicates(&mut self, is_on: bool) {
      let file = self.world_file();
      let is_on_now = regions::duplicates_allowed(&file.data());

      if is_on_now != is_on {
         self.checked("Advanced configuration", &file, |world| {
            regions::set_duplicates_allowed(world, is_on);
            Ok(())
         });
      }
   }

   /// Gives the chosen level the typed value of the chosen rule, or none.
   fn set_rule(&mut self, is_set: bool) {
      let label = if is_set { "Set rule" } else { "Clear rule" };
      let Some(key) = self.rule.rule.clone() else {
         self.desk.explain(label, "level and rule");
         return;
      };

      if let Some((kind, name)) = self.level_for(label) {
         let value = is_set.then(|| typed_value(&self.rule.text));
         self
            .desk
            .edit(label, |world| regions::set_rule(world, kind, &name, &key, value));
      }
   }

   /// Gives the chosen map its own value of the chosen advanced rule, or none.
   fn set_map_rule(&mut self, is_set: bool) {
      let label = if is_set { "Set map rule" } else { "Clear map rule" };
      let map = self.chosen.as_ref().and_then(Node::map).map(str::to_string);
      let Some((map, key)) = map.zip(self.map_rule.rule.clone()) else {
         self.desk.explain(label, "map and advanced rule");
         return;
      };

      match self.desk.world.map(&map) {
         Ok(document) => {
            let value = is_set.then(|| typed_value(&self.map_rule.text));
            self.checked(label, &document, |map| regions::set_map_rule(map, &key, value));
         }
         Err(refused) => self.desk.warn(label, refused.message()),
      }
   }

   /// The level a new one goes into: the chosen one of the kind above, or the one above the chosen.
   fn level_above(&self, wanted: LevelKind) -> Option<String> {
      let file = self.world_file();
      let world = file.data();

      let (mut kind, mut name) = match &self.chosen {
         None => return regions::level_names(&world, wanted).into_iter().next(),
         Some(Node::Map(map)) => {
            let [outer, region, _] = regions::chain(&world, map)?;
            return Some(if wanted == LevelKind::World { outer } else { region });
         }
         Some(Node::Level(kind, name)) => (*kind, name.clone()),
      };

      while kind != wanted
         && let Some(above) = kind.above()
      {
         name = regions::parent_of(&world, kind, &name)?;
         kind = above;
      }

      if kind == wanted {
         return Some(name);
      }

      // A world is chosen for a new subregion: its first region.
      let level = regions::find(&world, kind, &name)?;
      let first = level.entries(kind.children_key()).first()?;
      first.text("name").map(str::to_string)
   }

   fn ask_for_level(&mut self, kind: LevelKind) {
      let word = kind.text();
      let title = format!("Add {word}");

      if let Some(above) = kind.above()
         && self.level_above(above).is_none()
      {
         let missing = format!("{} to put it in (add one first)", above.text());
         self.desk.explain(&title, &missing);
         return;
      }

      self.desk.ask_name(
         &format!("{ADD_PREFIX}{word}"),
         &title,
         &format!("Name of the new {word}:"),
         "",
      );
   }

   fn add_level(&mut self, kind: LevelKind, name: &str) {
      let parent = kind.above().and_then(|above| self.level_above(above));
      let added = self.desk.edit(&format!("Add {}", kind.text()), |world| {
         regions::add_level(world, kind, name, parent.as_deref())
      });

      if added.is_some() {
         self.choose(Some(Node::Level(kind, name.to_string())));
      }
   }

   fn ask_for_new_name(&mut self) {
      if let Some((kind, name)) = self.level_for("Rename") {
         let label = format!("New name of {} {name}:", kind.text());
         self.desk.ask_name(RENAME, "Rename", &label, &name);
      }
   }

   fn rename_level(&mut self, new: &str) {
      if let Some((kind, name)) = self.level_for("Rename") {
         let label = format!("Rename {}", kind.text());
         let renamed = self
            .desk
            .edit(&label, |world| regions::rename_level(world, kind, &name, new));

         if renamed.is_some() {
            self.choose(Some(Node::Level(kind, new.to_string())));
         }
      }
   }

   fn remove_level(&mut self) {
      if let Some((kind, name)) = self.level_for("Remove") {
         self.desk.edit(&format!("Remove {}", kind.text()), |world| {
            regions::remove_level(world, kind, &name)
         });
      }
   }

   fn move_map(&mut self) {
      let Some(map) = self.chosen.as_ref().and_then(Node::map).map(str::to_string) else {
         self.desk.explain("Move map", "map");
         return;
      };
      let target = self.target.clone();
      self
         .desk
         .edit("Move map", |world| regions::move_map(world, &map, &target, None));
   }

   /// Reads everything shown again when the world or the chosen row changed.
   fn follow(&mut self) {
      let world = self.world_file();
      let is_there = match &self.chosen {
         Some(Node::Level(kind, name)) => regions::find(&world.data(), *kind, name).is_some(),
         Some(Node::Map(name)) => {
            regions::has_tree(&world.data()) && self.desk.world.map_names().contains(name)
         }
         None => true,
      };

      if !is_there {
         self.choose(None);
      }

      let now = Some((self.world_revision(), self.chosen.clone()));

      if self.seen == now {
         return;
      }

      self.read();
      self.read_values();
      // Reading may have opened maps.
      self.seen = Some((self.world_revision(), self.chosen.clone()));
      let targets = regions::level_names(&world.data(), LevelKind::Subregion);

      if !targets.contains(&self.target) {
         self.target = targets.into_iter().next().unwrap_or_default();
      }
   }
}

/// The value a text stands for: JSON, or a bare word as a name.
fn typed_value(text: &str) -> Json {
   json::parse(text).unwrap_or_else(|_| stripped(text).into())
}

impl Panel for RegionsPanel {
   fn id(&self) -> &'static str {
      "regions"
   }

   fn title(&self) -> &'static str {
      "Regions"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   /// The world's file, or the map whose own rule changed last.
   fn document(&self) -> Option<DocumentRef> {
      self.desk.last_edited().or_else(|| Some(self.world_file()))
   }

   fn refresh(&mut self) {
      self.follow();
   }

   fn form(&self) -> Element {
      Element::group(Kind::Split, "regions_page", vec![self.tree(), self.rules()])
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = || input.text().unwrap_or_default().to_string();

      match id {
         "tree" => {
            if let Some(key) = input.text() {
               self.choose(Node::of_key(key));
            }
         }
         "rules" => {
            if let Some(key) = input.text() {
               self.rule.rule = Some(key.to_string()).filter(|key| !key.is_empty());
               self.rule.text = self.own_value(key);
            }
         }
         "map_rules" => {
            if let Some(key) = input.text() {
               self.map_rule.rule = Some(key.to_string()).filter(|key| !key.is_empty());
               self.map_rule.text = self.own_map_value(key);
            }
         }
         "value" => self.rule.text = text(),
         "map_value" => self.map_rule.text = text(),
         "label" => self.label = text(),
         "target" => self.target = text(),
         "advanced" => self.is_advanced_open = input.flag(),
         "duplicates" => self.set_duplicates(input.flag()),
         "set_rule" => self.set_rule(true),
         "clear_rule" => self.set_rule(false),
         "set_label" => self.set_label(),
         "set_map_rule" => self.set_map_rule(true),
         "clear_map_rule" => self.set_map_rule(false),
         "remove" => self.remove_level(),
         "move" => self.move_map(),
         RENAME => self.ask_for_new_name(),
         "from_groups" => {
            self.desk.edit("Worlds tree from map groups", |world| {
               regions::from_map_groups(world, None)
            });
         }
         _ => {
            if let Some(kind) = id.strip_prefix(ADD_PREFIX).and_then(LevelKind::named) {
               self.ask_for_level(kind);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(name) = answer.value("name").map(stripped) else {
         return;
      };

      if id == RENAME {
         self.rename_level(name);
      } else if let Some(kind) = id.strip_prefix(ADD_PREFIX).and_then(LevelKind::named) {
         self.add_level(kind, name);
      }
   }
}
