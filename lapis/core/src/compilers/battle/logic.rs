//! The effect logic of a battle: its sources, what the owners without any do, and the bank they become.

use std::path::{Path, PathBuf};

use indexmap::{IndexMap, IndexSet};

use super::common::{NONE8, Texts, is_true, joined, number, part, position};
use super::conditions::distinct_names;
use super::layout::Layout;
use super::manifest::{Sources, system_reason};
use super::pipelines::{HandlerRef, POINT_BASE, PointTable};
use super::templates::{condition_template, status_template, volatile_template, weather_template};
use super::texts::ABSENT_MESSAGE;
use crate::compilers::effects::hooks::{YIELD_HOOKS, is_condition_kind};
use crate::compilers::effects::{
   self, Bank, Catalog, Compiler, HANDLER_POINT, Handler, POSITION, PROGRAM_YIELDS, SOURCE_FILE, SourceError,
};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::manifests::asset_key;
use crate::compilers::ruleset::contract::POINT_VALUE_RANGE;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// The kinds of owners with logic, and the lists they are in.
pub const LOGIC_KINDS: [(&str, &str); 8] = [
   ("move", "moves"),
   ("passive", "passives"),
   ("item", "items"),
   ("status", "statuses"),
   ("weather", "weathers"),
   ("volatile", "volatiles"),
   ("side_condition", "side_conditions"),
   ("field_condition", "field_conditions"),
];

/// The kind of an owner that is in no list.
pub const GLOBAL_KIND: &str = "global";

/// What a battle runs of a global owner.
pub const GLOBAL_HOOKS: [&str; 5] = ["encounter", "encounter_made", "steps", "combine", "hatch"];

/// The kind that has no point sources.
const POINTLESS_KIND: &str = "field_condition";

/// Most texts.
pub const MAX_TEXTS: usize = 0x7FFF;

/// Most cues.
pub const MAX_CUES: usize = 0xFF;

/// The placeholders of the texts.
const TEXT_PLACEHOLDERS: [&str; 2] = ["user", "target"];

/// What messages add to the name of logic made from a condition's data.
const TEMPLATE_SUFFIX: &str = " (template)";

/// What owners have by kind and name.
#[derive(Clone, Debug)]
pub struct OwnerTable<T> {
   entries: IndexMap<String, T>,
}

impl<T> Default for OwnerTable<T> {
   fn default() -> Self {
      Self {
         entries: IndexMap::new(),
      }
   }
}

impl<T> OwnerTable<T> {
   /// What an owner has.
   pub fn find(&self, kind: &str, name: &str) -> Option<&T> {
      self.entries.get(&format!("{kind} {name}"))
   }

   /// Every owner's kind and name with what it has.
   pub fn iter(&self) -> impl Iterator<Item = (&str, &str, &T)> {
      self.entries.iter().map(|(key, value)| {
         let (kind, name) = key.split_once(' ').unwrap_or((key, ""));
         (kind, name, value)
      })
   }

   fn insert(&mut self, kind: &str, name: &str, value: T) {
      self.entries.insert(format!("{kind} {name}"), value);
   }
}

/// The logic of owners, without their handlers of points.
pub type LogicTable = OwnerTable<Json>;

/// Reads the battle's effect sources: the owners of all of them.
pub fn load_sources(
   paths: Option<&Json>,
   folder: &Path,
   at: &str,
   files: &mut Vec<PathBuf>,
   sources: &Sources<'_>,
) -> Outcome<Vec<Json>> {
   let Some(paths) = paths.filter(|paths| !paths.is_null()) else {
      return Ok(Vec::new());
   };
   let paths: Option<Vec<&str>> = paths
      .as_array()
      .and_then(|paths| paths.iter().map(Json::as_text).collect());
   let Some(paths) = paths else {
      refuse!("{at}: effects must be a list of .ceffect paths");
   };
   let mut owners = Vec::new();

   for name in paths {
      let path = resolved(&folder.join(name));
      files.push(path.clone());
      let text = match sources.get(&path) {
         Some(Json::Text(text)) => text.clone(),
         Some(_) => refuse!("{at}: the unsaved source of {name} must be its text"),
         None if !path.is_file() => refuse!("{at}: effects lists {name}, which does not exist"),
         None => std::fs::read_to_string(&path).map_err(|problem| {
            StudioError::new(format!("{at}: cannot read {name} ({})", system_reason(&problem)))
         })?,
      };
      let tree = effects::parse_with_positions(&text, name)
         .map_err(|problem| StudioError::new(format!("{at}: {problem}")))?;

      for owner in tree.entries("owners").iter().filter(|owner| owner.has("owner")) {
         owners.push(read_owner(owner.clone(), name)?);
      }
   }

   Ok(owners)
}

/// Checks that a battle runs an owner, and notes the file of its handlers.
fn read_owner(mut owner: Json, file: &str) -> Outcome<Json> {
   let (kind, name) = effects::owner_key(&owner);

   if kind != GLOBAL_KIND && !LOGIC_KINDS.iter().any(|(own, _)| *own == kind) {
      let kinds = LOGIC_KINDS.iter().map(|(own, _)| *own).chain([GLOBAL_KIND]);
      refuse!(
         "{file}: {kind} {}: a battle's .ceffect holds {} owners",
         repr_text(name),
         joined(kinds, "")
      );
   }

   let mut handlers = owner.entries("handlers").iter();

   if kind == GLOBAL_KIND && handlers.any(|handler| position(&GLOBAL_HOOKS, handler.get("on")).is_none()) {
      refuse!(
         "{file}: global {}: a battle runs a global owner's {} handlers only (no other hook, point or sub)",
         repr_text(name),
         GLOBAL_HOOKS.join(", ")
      );
   }

   for handler in owner.list_mut("handlers").into_iter().flatten() {
      handler.set(SOURCE_FILE, file);
   }

   Ok(owner)
}

/// Separates the handlers of points from the rest of the logic.
pub fn split_points(owners: Vec<Json>) -> Outcome<(LogicTable, PointTable)> {
   let mut logic = LogicTable::default();
   let mut points = PointTable::default();

   for mut owner in owners {
      let (kind, name) = effects::owner_key(&owner);
      let (kind, name) = (kind.to_string(), name.to_string());

      if logic.find(&kind, &name).is_some() {
         refuse!("{kind} {} has logic twice", repr_text(&name));
      }

      let (own, others): (Vec<Json>, Vec<Json>) = owner
         .entries("handlers")
         .iter()
         .cloned()
         .partition(|handler| handler.has("point"));

      if !own.is_empty() && kind == POINTLESS_KIND {
         refuse!(
            "{kind} {}: {}s have no point source (point handlers belong to passives, items, statuses, weathers, moves, \
             volatiles and side conditions)",
            repr_text(&name),
            kind.replace('_', " ")
         );
      }

      owner.set("handlers", Json::Array(others));
      owner.remove(POSITION);
      logic.insert(&kind, &name, owner);
      points.insert(&kind, &name, own);
   }

   Ok((logic, points))
}

/// The texts effect logic shows: their names and codes.
pub fn effect_texts(battle: &Json, at: &str, texts: &Texts) -> Outcome<(Vec<String>, Vec<Json>)> {
   let empty = Json::Object(Default::default());
   let source = battle.get("texts").unwrap_or(&empty);
   let Some(source) = source.as_object().filter(|source| source.len() <= MAX_TEXTS) else {
      refuse!("{at}: texts must map names to texts (at most {MAX_TEXTS})");
   };
   let mut names = Vec::new();
   let mut found = Vec::new();

   for (name, text) in source {
      let codes = texts.encode(text, &format!("{at}: texts.{name}"), &TEXT_PLACEHOLDERS)?;
      names.push(name.clone());
      found.push(super::common::codes(&codes));
   }

   Ok((names, found))
}

/// A list of distinct names of a manifest.
pub fn distinct_list(manifest: &Json, key: &str, most: usize, at: &str) -> Outcome<Vec<String>> {
   let names = manifest.get(key).map_or(Some(Vec::new()), distinct_names);
   match names.filter(|names| names.len() <= most) {
      Some(names) => Ok(names),
      None => refuse!("{at}: {key} must be a list of distinct names (at most {most})"),
   }
}

/// What the effect compiler's catalog is made of.
pub struct CatalogScope<'a> {
   /// The battle's names by list.
   pub names: &'a Json,
   /// The names of the stages.
   pub stages: &'a [String],
   /// The record's layout, when it compiles.
   pub layout: Option<&'a Layout>,
   /// The names of the ruleset's points.
   pub points: Vec<&'a str>,
   /// The names of the texts.
   pub texts: &'a [String],
   /// The names of the cues.
   pub cues: &'a [String],
   /// The conditions with their texts.
   pub conditions: &'a Json,
}

/// The names effect logic can use.
pub fn battle_catalog(scope: &CatalogScope<'_>) -> Outcome<Catalog> {
   let names = scope.names;
   let texts = |names: &[String]| Json::array(names.iter().map(String::as_str));
   let mut structure = Json::Object(Default::default());

   for list in [
      "types",
      "categories",
      "moves",
      "items",
      "passives",
      "stats",
      "move_flags",
      "tags",
      "species_fields",
      "delayed_hits",
      "forms",
      "field_effects",
      "step_effects",
      "combine_methods",
      "combine_slots",
      "combine_items",
      "encounter_methods",
      "map_kinds",
      "battle_kinds",
      "times_of_day",
      "resources",
   ] {
      structure.set(list, Json::array(names.entries(list).iter().cloned()));
   }

   for list in [
      "statuses",
      "volatiles",
      "weathers",
      "side_conditions",
      "field_conditions",
   ] {
      structure.set(list, part(scope.conditions, list).clone());
   }

   let mut species = names
      .entries("species")
      .iter()
      .map(|name| {
         Ok((
            asset_key("species", name.as_text().unwrap_or_default(), "")?,
            name,
         ))
      })
      .collect::<Outcome<Vec<_>>>()?;
   species.sort_by_key(|own| own.0);
   structure.set(
      "species",
      Json::array(species.into_iter().map(|(_, name)| name.clone())),
   );
   structure.set("stages", texts(scope.stages));
   structure.set("texts", texts(scope.texts));
   structure.set("cues", texts(scope.cues));
   let messages = names.entries("messages").iter();
   structure.set(
      "messages",
      Json::array(messages.map(|name| name.as_text().unwrap_or(ABSENT_MESSAGE))),
   );
   let roles = scope.layout.into_iter().flat_map(|layout| {
      let ids = layout.ids.iter();
      ids.map(move |(name, id)| (name, id, layout.is_unstored(name)))
   });
   let roles = roles.map(|(name, id, is_unstored)| {
      let mut role = Json::object([("name", name.as_str().into()), ("id", (*id).into())]);

      if is_unstored {
         role.set("stored", false);
      }

      role
   });
   structure.set("roles", Json::array(roles));
   let points = scope.points.iter().map(|name| {
      Json::object([
         ("name", (*name).into()),
         ("range", super::common::pair(POINT_VALUE_RANGE)),
      ])
   });
   structure.set("points", Json::array(points));
   Catalog::new(&structure).map_err(SourceError::into_refusal)
}

/// An owner without logic of its own.
fn empty_owner(kind: &str, name: &str, announces: bool) -> Json {
   let key = Json::object([("kind", kind.into()), ("name", name.into())]);
   let mut owner = Json::object([("owner", key), ("handlers", Json::Array(Vec::new()))]);

   if announces {
      owner.set("announce", true);
   }

   owner
}

/// What a move with power does when it has no logic: hit, with places to stop at in between.
fn standard_hit(name: &str) -> Outcome<Json> {
   const SOURCE: &str = "move \"standard\" {\n hit {\n  if target.alive and user.alive {\n   damage;\n   yield;\n  }\n  \
                         yield;\n }\n}\n";
   let tree = effects::parse(SOURCE, "").map_err(SourceError::into_refusal)?;
   let mut owner = tree.entries("owners")[0].clone();

   if let Some(key) = owner.get_mut("owner") {
      key.set("name", name);
   }

   Ok(owner)
}

/// The hit of a move with power whose logic has none.
fn default_hit() -> Json {
   let damage = Json::object([("stmt", "damage".into())]);
   Json::object([("phase", "hit".into()), ("body", Json::array([damage]))])
}

/// A condition's logic: what its data makes, then its own.
fn with_template(own: Option<&Json>, template: &str, kind: &str, name: &str, tags: &[Json]) -> Outcome<Json> {
   let mut owner = own.cloned().unwrap_or_else(|| empty_owner(kind, name, false));

   if template.is_empty() && tags.is_empty() {
      return Ok(owner);
   }

   let mut handlers = Vec::new();

   if !template.is_empty() {
      let made = effects::parse(template, &format!("{kind} {name}{TEMPLATE_SUFFIX}"))
         .map_err(SourceError::into_refusal)?;
      handlers.extend_from_slice(made.entries("owners")[0].entries("handlers"));
   }

   handlers.extend_from_slice(owner.entries("handlers"));
   let own_tags = owner.entries("tags").iter().filter(|tag| !tags.contains(tag));
   let all_tags: Vec<Json> = tags.iter().chain(own_tags).cloned().collect();
   owner.set("handlers", Json::Array(handlers));

   if !all_tags.is_empty() {
      owner.set("tags", Json::Array(all_tags));
   }

   Ok(owner)
}

/// The compiled lists whose entries have logic.
pub struct LogicParts<'a> {
   /// The moves.
   pub moves: &'a mut [Json],
   /// The passives.
   pub passives: &'a mut [Json],
   /// The items, without the empty first one.
   pub items: &'a mut [Json],
   /// The statuses, without the empty first one.
   pub statuses: &'a mut [Json],
   /// The weathers.
   pub weathers: &'a mut [Json],
   /// The volatile statuses.
   pub volatiles: &'a mut [Json],
   /// The side conditions.
   pub side_conditions: &'a mut [Json],
   /// The field conditions.
   pub field_conditions: &'a mut [Json],
}

/// The compiled effect logic.
#[derive(Clone, Debug)]
pub struct Effects {
   /// Its programs, handlers and owners.
   pub bank: Bank,
   /// How many owners it has.
   pub owners: usize,
}

/// The names of the entries of a compiled condition list.
fn source_name(record: &Json) -> &str {
   record.text("source_name").unwrap_or_default()
}

/// Checks that the owners of logic are in their lists.
fn check_owners(logic: &LogicTable, names: &Json, at: &str) -> Outcome<()> {
   let mut known: IndexMap<&str, IndexSet<&str>> = IndexMap::new();

   for (kind, list) in LOGIC_KINDS {
      known.insert(
         kind,
         names.entries(list).iter().filter_map(Json::as_text).collect(),
      );
   }

   for (kind, name, _) in logic.iter() {
      if kind != GLOBAL_KIND && !known[kind].contains(name) {
         let list = LOGIC_KINDS
            .iter()
            .find(|(own, _)| *own == kind)
            .map_or("", |own| own.1);
         refuse!(
            "{at}: .ceffect logic of an unknown {kind} {} (not in the manifest's {list})",
            repr_text(name)
         );
      }
   }

   Ok(())
}

/// The logic of every owner, in the order of the lists.
fn owner_nodes(
   parts: &LogicParts<'_>,
   names: &Json,
   categories: &[Json],
   logic: &LogicTable,
) -> Outcome<Vec<Json>> {
   let mut nodes = Vec::new();
   let list_name = |list: &str, index: usize| names.entries(list)[index].as_text().unwrap_or_default();

   for (index, own) in parts.moves.iter().enumerate() {
      let name = list_name("moves", index);
      let category = &categories[number(own, "category") as usize];
      let hits = number(category, "offense") != NONE8 && number(own, "power") != 0;
      let is_hit = |handler: &Json| handler.text("phase") == Some("hit");
      nodes.push(match logic.find("move", name) {
         None if hits => standard_hit(name)?,
         None => empty_owner("move", name, false),
         Some(node) => {
            let mut node = node.clone();

            if hits && !node.entries("handlers").iter().any(is_hit) {
               node.list_or_new("handlers").push(default_hit());
            }

            node
         }
      });
   }

   for (kind, list, records) in [
      ("passive", "passives", &*parts.passives),
      ("item", "items", &*parts.items),
   ] {
      for (index, record) in records.iter().enumerate() {
         let name = list_name(list, index);
         let announces = is_true(record, "announce");
         let mut node = match logic.find(kind, name) {
            Some(node) => node.clone(),
            None => empty_owner(kind, name, false),
         };

         if announces {
            node.set("announce", true);
         }

         nodes.push(node);
      }
   }

   for (index, status) in parts.statuses.iter().enumerate() {
      let name = list_name("statuses", index);
      let (own, template) = (logic.find("status", name), status_template(name, status));
      nodes.push(with_template(
         own,
         &template,
         "status",
         name,
         status.entries("tags"),
      )?);
   }

   for (index, weather) in parts.weathers.iter().enumerate() {
      let name = list_name("weathers", index);
      let (own, template) = (logic.find("weather", name), weather_template(name, weather));
      nodes.push(with_template(
         own,
         &template,
         "weather",
         name,
         weather.entries("tags"),
      )?);
   }

   for (kind, records) in [
      ("volatile", &*parts.volatiles),
      ("side_condition", &*parts.side_conditions),
      ("field_condition", &*parts.field_conditions),
   ] {
      for record in records {
         let name = source_name(record);
         let template = match kind {
            "volatile" => volatile_template(name, record),
            _ => condition_template(kind, name, record),
         };
         nodes.push(with_template(
            logic.find(kind, name),
            &template,
            kind,
            name,
            record.entries("tags"),
         )?);
      }
   }

   let globals = logic.iter().filter(|(kind, _, _)| *kind == GLOBAL_KIND);
   nodes.extend(globals.map(|(_, _, node)| node.clone()));
   Ok(nodes)
}

/// The first point handler of a record, and how many it has.
fn point_range(record: &Json) -> (usize, usize) {
   let count = |key: &str| number(record, key) as usize;

   if record.has("first_handler") {
      (count("first_handler"), count("handler_count"))
   } else {
      (count("first"), count("count"))
   }
}

/// Compiles the logic of everything that can have some. The records of the parts learn the number of their owner.
pub fn compile_logic(
   parts: LogicParts<'_>,
   names: &Json,
   categories: &[Json],
   logic: &LogicTable,
   catalog: &Catalog,
   handlers: &[HandlerRef],
   at: &str,
) -> Outcome<Effects> {
   check_owners(logic, names, at)?;
   let nodes = owner_nodes(&parts, names, categories, logic)?;
   let mut compiler = Compiler::new(&nodes, catalog, at)
      .run()
      .map_err(SourceError::into_refusal)?;

   if let Some(errors) = compiler.error_text() {
      return Err(StudioError::new(errors));
   }

   let records = parts
      .moves
      .iter_mut()
      .chain(parts.passives)
      .chain(parts.items)
      .chain(parts.statuses)
      .chain(parts.weathers)
      .chain(parts.volatiles)
      .chain(parts.side_conditions)
      .chain(parts.field_conditions);

   for (index, record) in records.enumerate() {
      record.set("owner", index);
      let (first, count) = point_range(record);
      let points = handlers[first..first + count].iter().map(|handler| Handler {
         hook: handler.hook - POINT_BASE,
         flags: HANDLER_POINT,
         program: handler.first as i64,
      });
      compiler.owners[index].handlers.extend(points);
   }

   for program in &compiler.programs {
      let owner = &compiler.owners[program.owner];
      let suspends = program.flags & PROGRAM_YIELDS != 0;

      if suspends && is_condition_kind(owner.kind) && YIELD_HOOKS.contains(&program.hook) {
         refuse!(
            "{at}: {}: residual phases cannot yield or ask in this engine yet",
            program.label
         );
      }
   }

   Ok(Effects {
      bank: Bank::new(&compiler),
      owners: nodes.len(),
   })
}
