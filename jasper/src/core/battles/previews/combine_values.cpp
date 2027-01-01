/// @file
/// See combine_values.h.
#include "battles/previews/combine_values.h"

#include <algorithm>
#include <numeric>
#include <set>

#include "battles/previews/member_values.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/rulesets/formula_math.h"

namespace jasper::battle_edits::combine_values
{

namespace
{

using battles::InputKind;
using battles::ValueScope;

constexpr const char* kLevel = "level";

bool is_of_record(InputKind kind)
{
   return kind == InputKind::Role || kind == InputKind::Stat || kind == InputKind::Knows ||
          kind == InputKind::Passive || kind == InputKind::HasType;
}

/// The values every species has: its number, its first stage's, its first type's, and the species fields.
void add_species(const BattleInfo& battle, Values& values, const std::string& prefix, std::optional<int> species)
{
   const std::vector<std::string>& parts = battles::WhenInput::parts();

   for (size_t i = 0; i < parts.size(); i++)
   {
      values[message(prefix, ".", parts[i])] =
         species ? member_values::part_of(battle, *species, static_cast<int>(i)) : 0;
   }

   for (const battles::SpeciesField& field : battle.species_fields)
   {
      values[message(prefix, ".", field.name)] = species ? at(battle.species, *species).fields.at(field.name) : 0;
   }
}

void add_record(const BattleInfo& battle, Values& values, const std::string& role, const Values& read,
                std::optional<int> species)
{
   for (const auto& [name, input] : battle.combine.scope->inputs)
   {
      if (is_of_record(input.kind))
      {
         auto found = read.find(name);
         values[message(role, ".", name)] = found != read.end() ? found->second : 0;
      }
   }

   add_species(battle, values, role, species);
}

/// What the levels and species of the creatures are together.
void add_aggregates(Values& values, const std::vector<int64_t>& levels, const std::vector<int>& kinds)
{
   int64_t sum = std::accumulate(levels.begin(), levels.end(), int64_t{0});
   int64_t count = static_cast<int64_t>(levels.size());
   values[ValueScope::kCount] = static_cast<int64_t>(kinds.size());
   values["level_sum"] = sum;
   values["level_avg"] = count > 0 ? sum / count : 0;
   values["level_min"] = count > 0 ? std::ranges::min(levels) : 0;
   values["level_max"] = count > 0 ? std::ranges::max(levels) : 0;
   values["same_species"] = std::set<int>(kinds.begin(), kinds.end()).size() == 1 ? 1 : 0;
}

} // namespace

std::pair<int, const battles::CombineMethod*> method_of(const BattleInfo& battle, const std::string& name)
{
   const std::vector<battles::CombineMethod>& methods = battle.combine.methods;
   auto name_of = [](const battles::CombineMethod& one) { return one.record.name; };
   int found = place_of_first(methods, [&](const battles::CombineMethod& one) { return one.record.name == name; });

   if (found < 0)
   {
      battles::refuse("no combination method ", battles::quote(name), " (", names_joined(methods, name_of), ")");
   }

   return {found, &at(methods, found)};
}

bool is_item(const json::Object& given)
{
   return given.contains(kItem) && !given.contains("species");
}

int item_of(const BattleInfo& battle, const json::Object& given)
{
   const std::string* name = given.text(kItem);

   if (name == nullptr)
   {
      return static_cast<int>(given.integer(kItem, 0));
   }

   int found = index_of(battle.names["items"], *name);

   if (found < 0)
   {
      battles::refuse(kItem, ": ", battles::quote(*name), " is not an item");
   }

   return found + 1;
}

Values of_record(const BattleInfo& battle, const json::Object& record, const State& state)
{
   return growth_values::of(
      battle, *battle.combine.scope, record,
      {.trigger = battles::field_compiler::kLeadTrigger, .context = state.context, .game = state.game});
}

Values of_inputs(const BattleInfo& battle, const std::vector<std::string>& roles,
                 const std::vector<std::optional<int>>& places, const std::vector<json::Object>& records,
                 const State& state)
{
   Values values;
   std::vector<int64_t> levels;
   std::vector<int> kinds;

   for (size_t i = 0; i < roles.size(); i++)
   {
      const json::Object* record = i < records.size() ? &records[i] : nullptr;

      if (!places[i])
      {
         values[message(roles[i], ".", kItem)] = record != nullptr ? item_of(battle, *record) : 0;
         continue;
      }

      if (record == nullptr)
      {
         add_record(battle, values, roles[i], {}, std::nullopt);
         continue;
      }

      Values read = of_record(battle, *record, state);
      int species = growth_values::species_of(battle, *record);
      auto level = read.find(kLevel);
      add_record(battle, values, roles[i], read, species);
      levels.push_back(level != read.end() ? level->second : 1);
      kinds.push_back(species);
   }

   add_aggregates(values, levels, kinds);

   for (const battles::ContextValue& one : battle.growth_rules.transformation.contexts)
   {
      values[one.name] = one.range.clamp(growth_values::context_value(one, state.context));
   }

   for (const battles::GameReference& one : battle.references)
   {
      values[message(one.kind, ".", one.name)] = member_values::state_of(one, state.game);
   }

   return values;
}

int64_t value_of(const BattleInfo& battle, int expression, const Values& values)
{
   const battles::ValueExpression& one = at(battle.combine.expressions, expression);
   return formula_math::evaluate(one.tree, values, one.constants);
}

Values of_species(const BattleInfo& battle, std::optional<int> species, const std::string& prefix)
{
   Values values;
   std::vector<std::string> types = battle.names["types"];
   add_species(battle, values, prefix, species);

   for (size_t i = 0; i < types.size(); i++)
   {
      bool has = species && std::ranges::count(at(battle.species, *species).types, static_cast<int>(i)) > 0;
      values[message(prefix, ".", ValueScope::type_word(types[i]))] = has ? 1 : 0;
   }

   return values;
}

Values with(Values values, const Values& others)
{
   for (const auto& [name, value] : others)
   {
      values[name] = value;
   }

   return values;
}

} // namespace jasper::battle_edits::combine_values
