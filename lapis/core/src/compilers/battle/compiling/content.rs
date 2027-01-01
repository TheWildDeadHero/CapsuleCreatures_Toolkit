//! The battle's creatures, who has them and where, checked against the record and the ruleset.

use std::path::PathBuf;

use super::frame::Frame;
use super::logic::Logic;
use super::manifests::Manifests;
use crate::compilers::battle::ai::check_ai_items;
use crate::compilers::battle::common::{name_of, number};
use crate::compilers::battle::content::{
   PartyScope, SpeciesScope, compile_parties, compile_species, species_numbers,
};
use crate::compilers::battle::inventory::{check_held_items, compile_inventory, item_hooks};
use crate::compilers::battle::presenters::PresenterCompiler;
use crate::compilers::battle::progression::compile_growth;
use crate::compilers::battle::resources::{check_costs, check_formulas, check_persist_roles};
use crate::compilers::battle::rules::check_formula_ranges;
use crate::compilers::battle::stats::compile_traits;
use crate::compilers::battle::turn::compile_formats;
use crate::compilers::battle::unowned_items::compile_unowned_items;
use crate::error::Outcome;
use crate::json::Json;

/// The battle's creatures, who has them and where.
pub(super) struct Content {
   pub(super) inventory: Json,
   pub(super) traits: Vec<Json>,
   pub(super) growth: Vec<Vec<i64>>,
   pub(super) species: Vec<Json>,
   pub(super) unowned_items: Json,
   pub(super) formats: Vec<Json>,
   pub(super) presenters: Vec<Json>,
   pub(super) parties: Vec<Json>,
}

impl Content {
   pub(super) fn compile(
      from: &Manifests,
      frame: &mut Frame,
      logic: &Logic,
      ai: &Json,
      species_fields: &[Json],
      files: &mut Vec<PathBuf>,
   ) -> Outcome<Self> {
      let (at, structure_at) = (from.at.as_str(), from.structure_at.as_str());
      let bank = &logic.effects.bank;
      let item_entries = from.list("items");
      let inventory = compile_inventory(
         &from.merged,
         item_entries,
         &logic.items,
         bank,
         &frame.limits,
         structure_at,
         at,
         &frame.texts,
      )?;
      let item_names: Vec<String> = item_entries
         .iter()
         .map(|entry| name_of(entry).to_string())
         .collect();
      let mut hooks = vec![Vec::new()];
      hooks.extend(logic.items[1..].iter().map(|item| item_hooks(item, bank)));
      check_held_items(from.list("parties"), item_entries, inventory.entries("items"), at)?;
      check_ai_items(ai, inventory.entries("items"), &hooks, &item_names, at)?;
      let ruleset_name = &from.ruleset_name;
      let traits = from.list("traits");
      let traits = compile_traits(
         traits,
         &frame.stats,
         &frame.ruleset,
         ruleset_name,
         at,
         &frame.texts,
      )?;
      let nothing = Json::object([]);
      let growth = from.section("growth").unwrap_or(&nothing);
      let growth = compile_growth(growth, &frame.ruleset, frame.level_max(), structure_at)?;
      let stat_names: Vec<String> = frame.stats.iter().map(|stat| name_of(stat).to_string()).collect();
      let scope = SpeciesScope {
         lookups: &frame.lookups,
         growth_names: &frame.growth_names,
         level_max: frame.level_max(),
         texts: &frame.texts,
         stat_names: &stat_names,
         types_per_species: number(&frame.chart, "types_per_species"),
         passive_slots: &frame.passive_slots,
         fields: species_fields,
      };
      let species = compile_species(from.list("species"), &scope, at)?;
      let item_fields = inventory.entries("items");
      let unowned_items = compile_unowned_items(&from.merged, &species, item_fields, at, structure_at)?;
      let formats = from.list("formats");
      let formats = compile_formats(formats, structure_at, &frame.texts, frame.layout.party_size)?;
      let mut compiler = PresenterCompiler {
         folder: &from.folder,
         texts: &frame.texts,
         files,
      };
      let presenters = compiler.compile(from.list("presenters"), at)?;
      let scope = PartyScope {
         species: &species_numbers(&species),
         lookups: &frame.lookups,
         rules: &frame.rules,
         texts: &frame.texts,
         layout: &frame.layout,
         passive_slots: &frame.passive_slots,
         profiles: ai,
      };
      let parties = compile_parties(from.list("parties"), &scope, at)?;
      let content = Self {
         inventory,
         traits,
         growth,
         species,
         unowned_items,
         formats,
         presenters,
         parties,
      };
      content.check(from, frame, logic)?;
      Ok(content)
   }

   /// Checks the records' layout and the ruleset's formulas against everything there is.
   fn check(&self, from: &Manifests, frame: &mut Frame, logic: &Logic) -> Outcome<()> {
      let (at, structure_at) = (from.at.as_str(), from.structure_at.as_str());
      let last = |count: usize| count as i64 - 1;
      let experience = self.growth.iter().flatten().copied().max().unwrap_or(0);
      frame.layout.check_fits(
         &[
            ("moves", logic.moves.len() as i64),
            ("held_item", last(logic.items.len())),
            ("trait", last(self.traits.len())),
            ("level", frame.level_max()),
            ("passive_selector", last(frame.passive_slots.len())),
            ("experience", experience),
         ],
         &format!("{structure_at}: monster_layout"),
      )?;
      check_formula_ranges(
         &frame.ruleset,
         &from.ruleset_name,
         &frame.rules,
         &self.species,
         &self.parties,
         &frame.layout,
         &mut frame.stats,
         &self.traits,
      )?;
      let formulas = frame.formulas(from);
      let (resources, layout, stats) = (&frame.resources, &frame.layout, &frame.stats);
      let stat_cap = number(&frame.rules, "stat_cap");
      check_formulas(resources, &logic.moves, formulas, layout, stat_cap, stats)?;
      check_persist_roles(resources, &logic.moves, formulas, layout, stats, structure_at)?;
      let entries = from.list("moves");
      check_costs(
         resources,
         &logic.moves,
         layout,
         &frame.rules,
         stats,
         at,
         entries,
         formulas,
      )
   }
}
