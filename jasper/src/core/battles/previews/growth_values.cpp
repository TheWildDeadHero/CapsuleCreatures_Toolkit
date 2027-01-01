/// @file
/// See growth_values.h.
#include "battles/previews/growth_values.h"

#include <algorithm>
#include <numeric>

#include "battles/entry_tools.h"
#include "battles/previews/member_values.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/generation_compiler.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/battles/when_rules.h"
#include "compilers/battles/when_scope.h"
#include "text.h"

namespace jasper::battle_edits
{

std::string GrowthChange::text_of(const std::optional<GrowthChange>& change)
{
   if (!change)
   {
      return "nothing happens";
   }

   if (change->kind == kBlocked)
   {
      return "blocked (the structure's blocked expression holds)";
   }

   if (change->kind == kForm)
   {
      return message("takes the form ", change->name, " (form ", change->form, ")");
   }

   return message("becomes ", change->name, change->also ? " (and " + *change->also + " joins the party)" : "",
                  change->takes_item ? ", using up the held item" : "");
}

namespace growth_values
{

namespace
{

using battles::GrowthCompiler;
using battles::InputKind;
using battles::RecordLayout;
using battles::SpeciesInfo;

constexpr const char* kSpecies = "species";
constexpr const char* kSpeciesKey = "species_key";
constexpr const char* kLevel = "level";
constexpr const char* kTrait = "trait";
constexpr const char* kItems = "items";

const SpeciesInfo& species_named(const BattleInfo& battle, const std::string& name)
{
   auto found = std::ranges::find(battle.species, name, &SpeciesInfo::name);

   if (found == battle.species.end())
   {
      deny("no species ", json::repr(name));
   }

   return *found;
}

int64_t value_at(const std::vector<int64_t>& list, size_t i)
{
   return i < list.size() ? list[i] : 0;
}

/// A computed role as a record holds it: a number, one for each stat, or a list.
json::Value shaped(const BattleInfo& battle, const battles::GenerationEntry& entry, const Values& values)
{
   json::Array made;

   for (int i = 0; i < std::max(entry.count, 1); i++)
   {
      made.add(derive(entry, values, i));
   }

   if (entry.count == 1)
   {
      return made[0];
   }

   if (!contains(RecordLayout::per_stat_roles(), entry.role))
   {
      return made;
   }

   json::Object by_stat;

   for (size_t i = 0; i < std::min(battle.stats.size(), made.size()); i++)
   {
      by_stat.set(battle.stats[i].name, made[i]);
   }

   return by_stat;
}

int64_t part_of(const json::Value& value, const battles::RecordPart& part, const BattleInfo& battle)
{
   if (!part.is_one_of_many)
   {
      int64_t whole = number(value);
      return part.mask == 0 ? whole : (whole >> part.shift) & part.mask;
   }

   size_t element = static_cast<size_t>(part.element);

   if (const json::Array* list = value.array())
   {
      return element < list->size() ? number((*list)[element]) : 0;
   }

   bool is_of_stats = value.object() != nullptr && contains(RecordLayout::per_stat_roles(), part.role);
   return is_of_stats ? value.object()->integer(battle.stats.at(element).name, 0) : 0;
}

bool is_computed(const battles::GenerationEntry& entry)
{
   return entry.kind == battles::generation_compiler::kDerived;
}

int bit_of(const std::string& trigger)
{
   return 1 << battles::position(battles::WhenScope::triggers(), trigger);
}

} // namespace

int64_t number(const json::Value& value)
{
   return value.integer() != nullptr ? *value.integer() : 0;
}

int species_of(const BattleInfo& battle, const json::Object& record)
{
   std::optional<std::string> name = text_in(record, kSpecies);
   int64_t key = record.integer(kSpeciesKey, 0);
   int found = place_of_first(battle.species, [&](const SpeciesInfo& one)
   {
      return name ? one.name == *name : one.key == key;
   });

   if (found < 0)
   {
      deny("the record does not fit the layout: ", json::repr(record.get(kSpecies)));
   }

   return found;
}

int form_of(const BattleInfo& battle, const json::Object& record)
{
   const std::optional<std::string>& role = battle.growth_rules.transformation.form_role_name;

   if (!role)
   {
      return 0;
   }

   return static_cast<int>(record.contains(*role) ? record.integer(*role, 0)
                                                  : derived(battle, record).integer(*role, 0));
}

json::Object derived(const BattleInfo& battle, const json::Object& record)
{
   Values values = inputs(battle, record);
   json::Object made;

   for (const battles::GenerationEntry& entry : battle.generation)
   {
      if (is_computed(entry))
      {
         made.set(entry.role, shaped(battle, entry, values));
      }
   }

   return made;
}

json::Object derived_again(const BattleInfo& battle, const json::Object& record, const std::set<std::string>& kept)
{
   json::Object made = record;

   for (const battles::GenerationEntry& entry : battle.generation)
   {
      if (is_computed(entry) && !kept.contains(entry.role) && battle.layout.find(entry.role))
      {
         made.set(entry.role, shaped(battle, entry, inputs(battle, made)));
      }
   }

   return made;
}

std::vector<int64_t> stats(const BattleInfo& battle, const json::Object& record)
{
   int species = species_of(battle, record);
   int form = form_of(battle, record);
   const std::vector<battles::FormInfo>& forms = at(battle.growth_rules.species, species).forms;
   const std::vector<int>& base = form >= 1 && form <= count_of(forms) ? at(forms, form - 1).base_stats
                                                                       : at(battle.species, species).base_stats;
   int64_t trait = record.integer(kTrait, 0);
   int64_t level = std::max(int64_t{1}, std::min(record.integer(kLevel, 1), int64_t{battle.rules.level_max}));
   std::vector<int64_t> found;

   for (size_t i = 0; i < battle.stats.size(); i++)
   {
      auto own = [&](const char* role)
      {
         const json::Object* values = record.child(role);
         return values != nullptr ? values->integer(battle.stats[i].name, 0) : 0;
      };
      int64_t percent = trait >= 0 && trait < count_of(battle.traits)
                           ? battle.traits[static_cast<size_t>(trait)].percent[i] : battles::kPercent;
      int64_t value = stat_of(battle, static_cast<int>(i), {base[i], own("stat_genes"), own("stat_training"),
                                                            own("stat_awaken"), level, percent});
      found.push_back(std::max(int64_t{1}, std::min(battles::kU16Max, value)));
   }

   return found;
}

int64_t stat_of(const BattleInfo& battle, int stat, const StatParts& parts)
{
   const std::string& formula = at(battle.stats, stat).formula;
   return battle.ruleset.stat_formulas.at(formula).run(Values
   {
      {"base", parts.base}, {"gene", parts.gene}, {"training", parts.training}, {"awaken", parts.awaken},
      {"level", parts.level}, {"trait_pct", parts.percent}});
}

std::vector<int64_t> stats_of(const BattleInfo& battle, const StatSource& source)
{
   const SpeciesInfo& one = species_named(battle, source.species);
   const battles::TraitInfo* trait =
      source.trait ? &at(battle.traits, index_of(battle.names["traits"], *source.trait)) : nullptr;
   std::vector<int64_t> found;

   for (size_t i = 0; i < battle.stats.size(); i++)
   {
      int64_t percent = trait != nullptr ? trait->percent[i] : battles::kPercent;
      found.push_back(stat_of(battle, static_cast<int>(i),
                              {one.base_stats[i], value_at(source.genes, i), value_at(source.training, i),
                               value_at(source.awaken, i), source.level, percent}));
   }

   return found;
}

Values of(const BattleInfo& battle, const json::Object& record, const Moment& moment)
{
   return of(battle, *battle.growth_rules.scope, record, moment);
}

Values of(const BattleInfo& battle, const battles::WhenScope& scope, const json::Object& record,
          const Moment& moment)
{
   json::Object full = derived(battle, record);

   for (const auto& [key, value] : record)
   {
      full.set(key, value);
   }

   std::optional<std::vector<int64_t>> stats_now;
   const SpeciesInfo& species = at(battle.species, species_of(battle, record));
   Values values;

   for (const auto& [name, input] : scope.inputs)
   {
      int64_t& value = values[name];

      switch (input.kind)
      {
      case InputKind::Role:
         value = part_of(full.get(input.part->role), *input.part, battle);
         break;
      case InputKind::Stat:
         stats_now = stats_now ? stats_now : stats(battle, record);
         value = at(*stats_now, input.index);
         break;
      case InputKind::Field:
         value = species.fields.at(at(battle.species_fields, input.index).name);
         break;
      case InputKind::Trigger:
         value = battles::position(battles::WhenScope::triggers(), moment.trigger);
         break;
      case InputKind::Item:
         value = moment.item && contains(battles::when_rules::item_triggers(), moment.trigger)
                    ? index_of(battle.names[kItems], *moment.item) + 1 : 0;
         break;
      case InputKind::Context:
         value = context_value(at(battle.growth_rules.transformation.contexts, input.index), moment.context);
         break;
      default:
         value = member_values::of(battle, input, record, moment.game);
         break;
      }
   }

   return values;
}

bool holds(const BattleInfo& battle, int rule, const Values& values)
{
   return at(battle.growth_rules.rules, rule).holds(values);
}

std::optional<GrowthChange> change_of(const BattleInfo& battle, const json::Object& record, const Moment& moment)
{
   const battles::GrowthInfo& growth = battle.growth_rules;
   Values values = of(battle, record, moment);
   int bit = bit_of(moment.trigger);

   if (growth.blocked && holds(battle, *growth.blocked, values))
   {
      return GrowthChange{GrowthChange::kBlocked};
   }

   const battles::SpeciesGrowth& species = at(growth.species, species_of(battle, record));

   for (const battles::TransformInfo& one : species.transforms)
   {
      if ((one.triggers & bit) != 0 && holds(battle, one.rule, values))
      {
         return GrowthChange{GrowthChange::kSpecies, one.into_name, 0, one.also_name, one.takes_item};
      }
   }

   int now = form_of(battle, record);

   for (int i = 0; i < count_of(species.forms); i++)
   {
      const battles::FormInfo& form = at(species.forms, i);

      if (form.rule && (form.triggers & bit) != 0 && i + 1 != now && holds(battle, *form.rule, values))
      {
         return GrowthChange{GrowthChange::kForm, form.name, i + 1};
      }
   }

   bool is_base = now != 0 && species.base_rule && (species.base_triggers & bit) != 0 &&
                  holds(battle, *species.base_rule, values);
   return is_base ? std::optional(GrowthChange{GrowthChange::kForm, GrowthCompiler::kBaseForm}) : std::nullopt;
}

std::vector<int64_t> trained(const BattleInfo& battle, std::vector<int64_t> training, const std::string& foe,
                             int64_t level)
{
   if (!battle.growth_rules.training)
   {
      return training;
   }

   const battles::TrainingInfo& rules = *battle.growth_rules.training;
   const SpeciesInfo& species = species_named(battle, foe);
   int64_t total = std::accumulate(training.begin(), training.end(), int64_t{0});

   for (size_t i = 0; i < rules.yields.size(); i++)
   {
      int field = rules.yields[i];
      int64_t given = field == battles::kNone8 ? 0 : species.fields.at(at(battle.species_fields, field).name);

      if (given == 0)
      {
         continue;
      }

      int64_t gain = battle.ruleset.formulas.at(rules.gain).run(
         std::vector<int64_t>{given, training[i], total, level});
      gain = std::min(gain, std::min(rules.total_cap - total, rules.stat_cap - training[i]));

      if (gain > 0)
      {
         training[i] += gain;
         total += gain;
      }
   }

   return training;
}

int64_t derive(const battles::GenerationEntry& entry, const Values& values, int element)
{
   Values with = values;
   with[battles::generation_compiler::kElement] = element;
   return entry.formula->run(with);
}

Values inputs(const BattleInfo& battle, const json::Object& record)
{
   Values values;

   for (const auto& [name, input] : battles::generation_compiler::inputs_of(battle.layout))
   {
      values[name] = (record.integer(input.role, 0) >> input.shift) & input.mask;
   }

   int64_t key = record.integer(kSpeciesKey, 0);
   const SpeciesInfo* species = nullptr;

   for (const SpeciesInfo& one : battle.species)
   {
      species = one.key == key ? &one : species;
   }

   for (const battles::SpeciesField& field : battle.species_fields)
   {
      values[battles::kSpeciesPrefix + field.name] = species != nullptr ? species->fields.at(field.name)
                                                                        : field.usual;
   }

   return values;
}

int64_t context_value(const battles::ContextValue& value, const json::Object& context)
{
   const json::Value& given = context.get(value.name);

   if (given.is_null())
   {
      return value.usual;
   }

   if (given.text() == nullptr)
   {
      return number(given);
   }

   if (!contains(value.values, *given.text()))
   {
      deny(json::repr(given), " is not in list");
   }

   return index_of(value.values, *given.text());
}

} // namespace growth_values
} // namespace jasper::battle_edits
