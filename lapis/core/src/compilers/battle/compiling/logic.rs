//! Everything of a battle with effect logic, and the names logic can use.

use indexmap::IndexMap;

use super::frame::{Conditions, Frame};
use super::manifests::{LISTS, Manifests};
use crate::compilers::battle::combine::{item_roles, qualified_roles, slot_names, slot_roles};
use crate::compilers::battle::common::{name_of, names_from, part};
use crate::compilers::battle::conditions::{CONDITION_TEXT, ConditionTexts, condition_entries};
use crate::compilers::battle::content::compile_holders;
use crate::compilers::battle::growth::form_names;
use crate::compilers::battle::logic::{
   CatalogScope, Effects, LogicParts, LogicTable, MAX_CUES, battle_catalog, compile_logic, distinct_list,
   effect_texts,
};
use crate::compilers::battle::pipelines::{HandlerRef, OwnerList, PointEntry, PointHandlers, PointTable};
use crate::compilers::battle::turn::check_delayed_phase;
use crate::compilers::effects::Catalog;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// The most handlers of points.
pub(super) const MAX_HANDLERS: usize = 0xFFFF;

/// Roles of combinations with the place of the slot each belongs to.
pub(super) fn slot_places(roles: IndexMap<String, Option<usize>>) -> impl Iterator<Item = Json> {
   roles.into_iter().map(|(name, input)| {
      let input = input.map_or(Json::Null, Json::from);
      Json::object([("name", name.into()), ("input", input)])
   })
}

/// Every name of a battle, by list.
pub(super) fn battle_names(
   from: &Manifests,
   frame: &Frame,
   conditions: &Conditions<'_>,
   species_fields: &[Json],
   context: &Json,
) -> Json {
   let mut names = context.clone();
   let of_key = |records: &[Json], key: &str| {
      let names = records.iter().map(|record| part(record, key).clone());
      Json::array(names)
   };

   for (key, _) in LISTS {
      names.set(key, of_key(from.list(key), "name"));
   }

   names.set("stats", of_key(&frame.stats, "name"));

   for (key, records) in [
      ("volatiles", &conditions.volatiles),
      ("side_conditions", &conditions.side_conditions),
      ("field_conditions", &conditions.field_conditions),
   ] {
      names.set(key, of_key(records, "source_name"));
   }

   let messages = frame
      .messages
      .iter()
      .map(|name| name.as_deref().map_or(Json::Null, Json::from));
   let methods = slot_names(&conditions.methods);
   let slots = slot_places(slot_roles(&methods)).chain(slot_places(qualified_roles(&methods)));
   names.set("move_flags", names_from(&frame.move_flags));
   names.set("tags", names_from(&conditions.tags));
   names.set("resources", of_key(&frame.resources, "name"));
   names.set("messages", Json::array(messages));
   names.set("species_fields", of_key(species_fields, "name"));
   names.set("delayed_hits", of_key(&conditions.delayed_hits, "name"));
   names.set("ai_profiles", part(&conditions.ai, "names").clone());
   names.set("forms", names_from(&form_names(from.list("species"))));
   names.set("field_effects", of_key(&conditions.field_effects, "name"));
   names.set("step_effects", of_key(&conditions.step_effects, "name"));
   names.set(
      "combine_methods",
      Json::array(conditions.methods.iter().map(|method| method.name)),
   );
   names.set("combine_slots", Json::array(slots));
   names.set("combine_items", Json::array(slot_places(item_roles(&methods))));
   names
}

/// The names of a list as texts.
pub(super) fn texts_in(names: &Json, key: &str) -> Vec<String> {
   let names = names.entries(key).iter();
   names
      .map(|name| name.as_text().unwrap_or_default().to_string())
      .collect()
}

/// Everything with effect logic, and the logic.
pub(super) struct Logic {
   pub(super) moves: Vec<Json>,
   pub(super) passives: Vec<Json>,
   pub(super) items: Vec<Json>,
   pub(super) handlers: Vec<HandlerRef>,
   pub(super) entries: Vec<PointEntry>,
   pub(super) texts: Vec<Json>,
   pub(super) catalog: Catalog,
   pub(super) effects: Effects,
}

/// The logic of the battle's effect files.
pub(super) struct Written {
   pub(super) logic: LogicTable,
   pub(super) points: PointTable,
}

impl Logic {
   pub(super) fn compile(
      from: &Manifests,
      frame: &Frame,
      conditions: &mut Conditions<'_>,
      names: &Json,
      mut moves: Vec<Json>,
      written: &Written,
   ) -> Outcome<Self> {
      let (at, structure_at) = (from.at.as_str(), from.structure_at.as_str());
      let texts = &frame.texts;
      let stage_names: Vec<String> = frame
         .stages
         .iter()
         .map(|stage| name_of(stage).to_string())
         .collect();
      let mut points = PointHandlers::new(&frame.ruleset.points, names, &stage_names)?;
      let mut handlers = Vec::new();
      let mut holders = |list: OwnerList, points: &mut PointHandlers<'_>| {
         let at = format!("{at}: {}", list.key());
         let entries = from.list(list.key());
         compile_holders(entries, list, &at, texts, &mut handlers, points, &written.points)
      };
      let mut passives = holders(OwnerList::Passives, &mut points)?;
      let mut items = vec![Json::Null];
      items.extend(holders(OwnerList::Items, &mut points)?);

      for (list, records) in [
         (OwnerList::Statuses, &mut conditions.statuses[1..]),
         (OwnerList::Weathers, &mut conditions.weathers[..]),
      ] {
         let entries = from.list(list.key());
         points.add_conditions(
            entries,
            list,
            records,
            &mut handlers,
            structure_at,
            &written.points,
         )?;
      }

      for (list, records, at) in [
         (OwnerList::Moves, &mut moves, at),
         (OwnerList::Volatiles, &mut conditions.volatiles, structure_at),
         (
            OwnerList::SideConditions,
            &mut conditions.side_conditions,
            structure_at,
         ),
      ] {
         let owners = texts_in(names, list.key());
         points.add_logic_points(&owners, list, records, &mut handlers, at, &written.points)?;
      }

      if handlers.len() > MAX_HANDLERS {
         refuse!("{at}: more than {MAX_HANDLERS} handlers");
      }

      let (mut text_names, mut codes) = effect_texts(&from.merged, at, texts)?;
      let own = ConditionTexts::new(
         [
            ("volatile", &conditions.volatiles),
            ("side_condition", &conditions.side_conditions),
            ("field_condition", &conditions.field_conditions),
         ],
         codes.len(),
      );
      text_names.extend(own.names.iter().cloned());
      codes.extend(own.codes.iter().cloned());
      let most_texts = CONDITION_TEXT as usize - 1;

      if codes.len() > most_texts {
         refuse!("{at}: more than {most_texts} owner texts (with the condition records' own)");
      }

      let cues = distinct_list(&from.merged, "cues", MAX_CUES, at)?;
      let entries = condition_entries(
         (&conditions.statuses, &texts_in(names, "statuses")),
         (&conditions.weathers, &texts_in(names, "weathers")),
         &conditions.volatiles,
         &conditions.side_conditions,
         &conditions.field_conditions,
         &own,
      );
      let catalog = battle_catalog(&CatalogScope {
         names,
         stages: &stage_names,
         layout: Some(&frame.layout),
         points: frame.ruleset.points.keys().map(String::as_str).collect(),
         texts: &text_names,
         cues: &cues,
         conditions: &entries,
      })?;
      let parts = LogicParts {
         moves: &mut moves,
         passives: &mut passives,
         items: &mut items[1..],
         statuses: &mut conditions.statuses[1..],
         weathers: &mut conditions.weathers,
         volatiles: &mut conditions.volatiles,
         side_conditions: &mut conditions.side_conditions,
         field_conditions: &mut conditions.field_conditions,
      };
      let effects = compile_logic(
         parts,
         names,
         &frame.categories,
         &written.logic,
         &catalog,
         &handlers,
         at,
      )?;
      check_delayed_phase(effects.bank.delays(), part(&frame.rules, "turn"), structure_at)?;
      Ok(Self {
         moves,
         passives,
         items,
         handlers,
         entries: points.entries,
         texts: codes,
         catalog,
         effects,
      })
   }
}
