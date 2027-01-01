/// @file
/// See rules_compiler.h.
#include "compilers/battles/rules_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/rulesets/formula_bounds.h"

namespace jasper::battles::rules_compiler
{

namespace
{

constexpr const char* kRewardWhy = "rewards are not negative and six of them add up inside int32";
constexpr const char* kPassed = "the engine passes values in that range";

/// Former keys of the rules, with where their tables are now.
const std::vector<std::pair<std::string, std::string>> kMovedToStages = {
   {"stat_stages", "each stat stage's \"table\""}, {"accuracy_stages", "the accuracy stage's \"table\""},
   {"crit_odds", "the crit stage's \"table\" (odds)"}};

const Keys kRulesKeys = {"stat_cap", "level_max", "rank_max", "self_hit", "fallback_move", "allow_eggs"};
const Keys kSelfHitKeys = {"power", "category"};

void refuse_former(const json::Value& value, const std::string& place, const std::string& where)
{
   const json::Object* given = value.object();

   if (given == nullptr)
   {
      return;
   }

   for (const char* old : {"confusion", "protect_chain"})
   {
      if (given->contains(old))
      {
         refuse(place, ".", old, " is gone: confusion and protection are volatile records (\"volatiles\": duration, "
                "chain {den, cap}, ...) and rules.self_hit {power, category} is the self-hit's");
      }
   }

   for (const auto& [key, now] : kMovedToStages)
   {
      if (given->contains(key))
      {
         refuse(where, ": rules.", key, " is gone: the stages hold their tables (\"stages\": ", now,
                ", with the stage's \"range\")");
      }
   }
}

/// The range of some numbers, or of one when there are none.
Bounds around(const std::vector<int>& values, int64_t missing)
{
   return values.empty() ? Bounds{missing, missing} : Bounds::around({values.begin(), values.end()});
}

void check_stat(const Ruleset& ruleset, const std::string& ruleset_name, StatInfo& stat, const Ranges& ranges)
{
   const Formula& formula = ruleset.stat_formulas.at(stat.formula);

   if (!Bounds{1, kU16Max}.holds(formula.range))
   {
      refuse(ruleset_name, ": stat_formulas.", stat.formula, ".range must lie within [1, ", kU16Max,
             "] (stats are stored in 16 bits and must be at least 1; stat ", quote(stat.name), ")");
   }

   Bounds found = bounds_of(formula.tree, ranges, ruleset.constants, ruleset_name + ": stat " + stat.name);
   stat.bounds = Bounds{std::max(found.low, formula.range.low), std::min(found.high, formula.range.high)};
}

} // namespace

const std::vector<std::pair<std::string, std::string>>& stat_input_roles()
{
   static const std::vector<std::pair<std::string, std::string>> kRoles = {
      {"gene", "stat_genes"}, {"training", "stat_training"}, {"awaken", "stat_awaken"}};
   return kRoles;
}

RulesInfo compile(const json::Value& value, const json::Array& category_entries,
                  const std::vector<CategoryInfo>& categories, const NameIndex& category_names,
                  const NameIndex& move_names, const std::string& where)
{
   std::string place = where + ": rules";
   refuse_former(value, place, where);
   const json::Object& given = check_keys(value, kRulesKeys, place);
   json::Value given_hit = given.get("self_hit", json::Object());
   std::string hit_place = place + ".self_hit";
   const json::Object& hit = check_keys(given_hit, kSelfHitKeys, hit_place);
   int first = place_of_first(categories, &CategoryInfo::is_damaging);
   json::Value usual = first >= 0 ? value_in(category_entries[static_cast<size_t>(first)], "name") : json::Value();
   json::Value category = hit.get("category", usual);
   int hit_category = category.is_null() ? -1 : category_names.of(category, hit_place + ".category");

   if (hit_category < 0 || !at(categories, hit_category).is_damaging())
   {
      refuse(hit_place, ".category must name a damaging category");
   }

   RulesInfo rules;
   rules.level_max = integer(given.get("level_max", kDefaultLevelMax), kMinLevelMax, kMaxLevelMax,
                             place + ".level_max");
   rules.stat_cap = integer(given.get("stat_cap", kU16Max), 1, kU16Max, place + ".stat_cap");
   rules.rank_max = integer(given.get("rank_max", kDefaultRankMax), 0, kU8Max, place + ".rank_max");
   rules.self_hit_power = integer(hit.get("power", 1), 1, kU8Max, hit_place + ".power");
   rules.self_hit_category = hit_category;

   if (const json::Value& fallback = given.get("fallback_move"); !fallback.is_null())
   {
      rules.fallback_move = move_names.of(fallback, place + ".fallback_move");
   }

   return rules;
}

void check_ranges(const Ruleset& ruleset, const std::string& ruleset_name, const RulesInfo& rules,
                  const std::vector<SpeciesInfo>& species, const std::vector<PartyInfo>& parties,
                  const RecordLayout& layout, std::vector<StatInfo>& stats, const std::vector<TraitInfo>& traits)
{
   Bounds level = {1, rules.level_max};
   std::vector<int> every_base;

   for (const SpeciesInfo& one : species)
   {
      append(every_base, one.base_stats);
   }

   std::vector<std::pair<std::string, Bounds>> needed = {{"base", around(every_base, 1)}};
   Ranges per_stat;

   for (const auto& [input, role] : stat_input_roles())
   {
      per_stat[input] = {0, layout.highest_value(role)};
      needed.emplace_back(input, per_stat[input]);
   }

   append(needed, std::vector<std::pair<std::string, Bounds>>
   {
      {"level", level}, {"yield", around(mapped(species, &SpeciesInfo::exp_yield), 0)}, {"victor_level", level},
      {"participants", {1, turn_compiler::kMaxBattlers}}, {"foe_rank", {0, rules.rank_max}}, {"outsider", kBoolRange},
      {"attempts", {0, turn_compiler::kMaxEscapeAttempts}},
      {"reward_base", around(mapped(parties, &PartyInfo::reward), 0)}});

   for (const auto& [input, need] : needed)
   {
      check_input(ruleset, ruleset_name, input, need, kPassed);
   }

   const Formula* reward = ruleset.formulas.find("reward");

   if (reward != nullptr && !Bounds{0, kMaxReward}.holds(reward->range))
   {
      refuse(ruleset_name, ": reward.range must lie within [0, ", kMaxReward, "] (", kRewardWhy, ")");
   }

   for (size_t i = 0; i < stats.size(); i++)
   {
      Ranges ranges = ruleset.inputs;

      for (const auto& [input, range] : per_stat)
      {
         ranges[input] = range;
      }

      std::vector<int> percents = mapped(traits, [&](const TraitInfo& trait) { return trait.percent[i]; });
      percents.push_back(kPercent);
      ranges["base"] = around(mapped(species, [&](const SpeciesInfo& one) { return one.base_stats[i]; }), 1);
      ranges["level"] = level;
      ranges["trait_pct"] = around(percents, kPercent);
      check_stat(ruleset, ruleset_name, stats[i], ranges);
   }
}

void check_input(const Ruleset& ruleset, const std::string& ruleset_name, const std::string& input,
                 const Bounds& need, const std::string& why)
{
   auto have = ruleset.inputs.find(input);
   bool is_there = have != ruleset.inputs.end();

   if (is_there && have->second.holds(need))
   {
      return;
   }

   std::string declared;

   if (is_there)
   {
      declared = "; it declares " + have->second.text();
   }

   refuse(ruleset_name, ": input ", quote(input), " must cover ", need.text(), " (", why, ")", declared);
}

} // namespace jasper::battles::rules_compiler
