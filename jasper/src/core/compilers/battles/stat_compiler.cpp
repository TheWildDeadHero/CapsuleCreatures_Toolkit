/// @file
/// See stat_compiler.h.
#include "compilers/battles/stat_compiler.h"

#include <algorithm>
#include <map>

#include "collections.h"
#include "compilers/battles/name_index.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battles
{

int StatInfo::flags() const
{
   return trait ? kTraitFlag : 0;
}

int StageInfo::kind_id() const
{
   return jasper::index_of(stat_compiler::stage_kinds(), scale.kind);
}

bool CategoryInfo::is_damaging() const
{
   return offense != kNone8;
}

int CategoryInfo::flags() const
{
   return is_damaging() ? 1 : 0;
}

namespace stat_compiler
{

namespace
{

constexpr const char* kStatKind = "stat";
constexpr const char* kCritKind = "crit";

/// Stages that are of no stat: accuracy, evasion and critical hits.
constexpr int kSingleKinds = 3;
constexpr size_t kStageFormulaArguments = 2;

const Keys kStatKeys = {"name", "label", "formula", "pool", "order", "odds", "trait", "transfer"};
const Keys kStageKeys = {"name", "kind", "stat", "label", "range", "table", "formula"};
const Keys kCategoryKeys = {"name", "offense", "defense"};
const Keys kTraitKeys = {"name", "up", "down", "pct"};

/// Stage formulas' numbers, in the order the stages name them.
using FormulaIds = std::map<std::string, int>;

std::vector<std::string> names_of_stats(const std::vector<StatInfo>& stats, auto test)
{
   return mapped(kept(stats, test), &StatInfo::name);
}

StatInfo stat(const json::Object& entry, const std::vector<StatInfo>& others, const Ruleset& ruleset,
              const std::string& ruleset_name, const std::string& place, const BattleTexts& texts)
{
   const std::string& name = text_in(entry, "name");

   if (entry.contains("stage"))
   {
      refuse(place, ".stage is gone: a stat has a stage when \"stages\" lists one for it ({\"stat\": \"", name,
             "\", \"range\": [lo, hi], \"table\": [...]})");
   }

   check_keys(entry, kStatKeys, place);

   if (!is_identifier(name))
   {
      refuse(place, ": a stat name is a lower-case identifier");
   }

   const std::string* formula = entry.text("formula");

   if (formula == nullptr || !ruleset.stat_formulas.contains(*formula))
   {
      refuse(place, ".formula: names a stat formula of ", ruleset_name, " (",
             listed(ruleset.stat_formulas.names(), "it has none"), "), got ", quote(entry.get("formula")));
   }

   bool pool = flag(entry, "pool", false, place);
   json::Value transfer = entry.get("transfer", name);

   if (transfer.text() == nullptr || transfer.text()->empty() ||
       std::ranges::find(others, *transfer.text(), &StatInfo::transfer) != others.end())
   {
      refuse(place, ".transfer: a key no other stat uses");
   }

   Codes label = texts.text(entry.get("label", name), place + ".label");
   bool order = flag(entry, "order", false, place);
   bool odds = flag(entry, "odds", false, place);
   bool trait = flag(entry, "trait", !pool, place);
   return {.name = name, .label = std::move(label), .formula = *formula, .pool = pool, .order = order, .odds = odds,
           .trait = trait, .transfer = *transfer.text()};
}

int stage_stat(const json::Object& entry, const std::string& kind, const std::vector<StageInfo>& others,
               const std::vector<StatInfo>& stats, const std::string& place)
{
   if (kind != kStatKind)
   {
      if (entry.contains(kStatKind))
      {
         refuse(place, ".stat: only a stage of kind stat names a stat");
      }

      if (std::ranges::any_of(others, [&](const StageInfo& other) { return other.scale.kind == kind; }))
      {
         refuse(place, ": a second ", kind, " stage (at most one)");
      }

      return kNone8;
   }

   int stat = index_of(stats, entry.get(kStatKind));

   if (stat < 0 || at(stats, stat).pool)
   {
      refuse(place, ".stat: one of ",
             join(names_of_stats(stats, [](const StatInfo& one) { return !one.pool; }), ", "),
             " (a stat other than the pool stat)");
   }

   if (at(stats, stat).stage != kNone8)
   {
      refuse(place, ".stat: ", at(stats, stat).name, " already has a stage");
   }

   return stat;
}

Bounds stage_range(const json::Value& value, const std::string& where)
{
   if (value.array() == nullptr || value.array()->size() != kPair)
   {
      refuse(where, ": [lo, hi] with lo <= 0 <= hi");
   }

   int low = integer((*value.array())[0], -ruleset_limits::kStageLimit, 0, where);
   int high = integer((*value.array())[1], 0, ruleset_limits::kStageLimit, where);
   return {low, high};
}

std::vector<Ratio> stage_table(const json::Value& value, const std::string& kind, int64_t count,
                               const std::string& where)
{
   const json::Array* rows = value.array();
   bool is_odds = kind == kCritKind;
   bool is_right = rows != nullptr && static_cast<int64_t>(rows->size()) == count &&
                   (is_odds || std::ranges::all_of(*rows, [](const json::Value& row)
                   {
                      return row.array() != nullptr && row.array()->size() == kPair;
                   }));

   if (!is_right)
   {
      refuse(where, ": ", count, " ", is_odds ? "odds" : "[num, den] pairs",
             ", one per stage of the range (lowest first)");
   }

   return mapped(*rows, [&](const json::Value& row) -> Ratio
   {
      if (is_odds)
      {
         Odds given = odds(row, where);
         return {given.number, given.of};
      }

      int number = integer((*row.array())[0], 1, kU8Max, where);
      return {number, integer((*row.array())[1], 1, kU8Max, where)};
   });
}

StageInfo stage(const json::Object& entry, const std::vector<StageInfo>& others, const std::vector<StatInfo>& stats,
                const Ruleset& ruleset, const std::string& ruleset_name, FormulaIds& formula_ids,
                const std::string& place, const BattleTexts& texts)
{
   json::Value given_kind = entry.get("kind", entry.contains(kStatKind) ? json::Value(kStatKind) : json::Value());

   if (position(stage_kinds(), given_kind) < 0)
   {
      refuse(place, ".kind: one of ", join(stage_kinds(), ", "), " (\"stat\" with \"stat\": a stat name)");
   }

   const std::string kind = *given_kind.text();
   int stat = stage_stat(entry, kind, others, stats, place);
   json::Value name = entry.get("name", stat != kNone8 ? json::Value(at(stats, stat).name) : json::Value());

   if (!is_identifier(name) || std::ranges::find(others, *name.text(), &StageInfo::name) != others.end())
   {
      refuse(place, ".name: a lower-case identifier no other stage uses (a stat's stage defaults to the stat's name)");
   }

   const std::string marked = " (" + *name.text() + ")";
   Bounds range = stage_range(entry.get("range"), place + ".range" + marked);
   std::optional<std::vector<Ratio>> table;
   std::optional<std::string> formula;
   const json::Value& given_formula = entry.get("formula");

   if (entry.contains("table"))
   {
      if (!given_formula.is_null())
      {
         refuse(place, marked, ": a table or a formula, not both");
      }

      table = stage_table(entry.get("table"), kind, range.high - range.low + 1, place + ".table" + marked);
   }

   if (!given_formula.is_null())
   {
      const std::string* named = given_formula.text();
      const OrderedMap<Formula> formulas = ruleset.named_formulas();
      const Formula* found = named != nullptr ? formulas.find(*named) : nullptr;
      bool is_usable = kind != kCritKind && found != nullptr && found->inputs.size() == kStageFormulaArguments;

      if (!is_usable)
      {
         refuse(place, ".formula", marked, ": a named formula of ", ruleset_name,
                " with two args (the value and the stage value); the crit stage takes odds instead");
      }

      formula = *named;
      formula_ids.try_emplace(*formula, count_of(formula_ids));
   }

   Codes label = entry.contains("label") ? texts.text(entry.get("label"), place + ".label")
                 : stat != kNone8        ? at(stats, stat).label
                                         : texts.text(name, place + ".name");
   bool is_crit = kind == kCritKind;
   StageScale scale = {.kind = kind, .range = range, .table = {}, .odds = {}, .formula = formula};
   (is_crit ? scale.odds : scale.table) = table;
   return {.name = *name.text(), .label = std::move(label), .scale = std::move(scale), .stat = stat,
           .formula_id = formula ? formula_ids.at(*formula) : kNone8};
}

TraitInfo trait(const json::Object& entry, const std::vector<StatInfo>& stats, const std::vector<std::string>& usable,
                const std::string& place, const BattleTexts& texts)
{
   const json::Value& up = entry.get("up");
   const json::Value& down = entry.get("down");
   std::vector<int> percent(stats.size(), kPercent);
   json::Array changes = {kPercent, kPercent};

   if (!up.is_null() || !down.is_null())
   {
      const json::Array* given = entry.array("pct");

      if (given == nullptr || given->size() != kPair)
      {
         refuse(place, ".pct: [raised %, lowered %] (a trait with \"up\" or \"down\" states its percentages)");
      }

      changes = *given;
   }

   auto change = [&](const char* key, const json::Value& stat, const json::Value& by)
   {
      if (stat.is_null())
      {
         return;
      }

      if (position(usable, stat) < 0)
      {
         refuse(place, ".", key, ": one of ", join(usable, ", "), " (a stat with the trait flag)");
      }

      percent[static_cast<size_t>(index_of(stats, stat))] = integer(by, 1, kU8Max, place + ".pct");
   };
   change("up", up, changes[0]);
   change("down", down, changes[1]);

   if (!up.is_null() && up == down)
   {
      percent[static_cast<size_t>(index_of(stats, up))] = kPercent;
   }

   return {.name = texts.text(entry.get("name"), place + ".name"), .percent = std::move(percent)};
}

/// Refuses stats of which not exactly one has a role.
void check_single(const std::vector<std::string>& chosen, const std::string& role, const std::string& where)
{
   if (chosen.size() != 1)
   {
      refuse(where, ": exactly one stat is the ", role, " stat, got ", chosen.size(),
             chosen.empty() ? "" : " (" + join(chosen, ", ") + ")");
   }
}

} // namespace

const std::vector<std::string>& stage_kinds()
{
   static const std::vector<std::string> kKinds = {kStatKind, "accuracy", "evasion", kCritKind};
   return kKinds;
}

std::vector<StatInfo> compile_stats(const json::Value& value, const Ruleset& ruleset, const std::string& ruleset_name,
                                    int most, const std::string& where, const BattleTexts& texts)
{
   const json::Array* entries = value.array();

   if (entries == nullptr || entries->empty())
   {
      refuse(where, ": stats must list at least one stat");
   }

   if (count_of(*entries) > most)
   {
      refuse(where, ": at most ", most, " stats on this platform, got ", entries->size());
   }

   // Every stat has a name of its own.
   NameIndex names(kStatKind, *entries, where + ": stats");
   std::vector<StatInfo> stats;

   for (const json::Value& entry : *entries)
   {
      std::string place = message(where, ": stats[", stats.size(), "] (", text_in(object_in(entry), "name"), ")");
      stats.push_back(stat(object_in(entry), stats, ruleset, ruleset_name, place, texts));
   }

   check_single(names_of_stats(stats, [](const StatInfo& one) { return one.pool; }), "pool", where);
   check_single(names_of_stats(stats, [](const StatInfo& one) { return one.order; }), "order", where);
   std::vector<std::string> with_odds = names_of_stats(stats, [](const StatInfo& one) { return one.odds; });

   if (with_odds.size() > 1)
   {
      refuse(where, ": at most one stat is the odds stat, got ", with_odds.size(), " (", join(with_odds, ", "), ")");
   }

   return stats;
}

std::vector<StageInfo> compile_stages(const json::Value& value, std::vector<StatInfo>& stats, const Ruleset& ruleset,
                                      const std::string& ruleset_name, int max_stats, const std::string& where,
                                      const BattleTexts& texts)
{
   json::Array entries;

   if (value.array() != nullptr)
   {
      entries = *value.array();
   }
   else if (!value.is_null())
   {
      refuse(where, ": stages must be a list");
   }

   int most = kSingleKinds + max_stats - 1;

   if (count_of(entries) > most)
   {
      refuse(where, ": at most ", most, " stages on this platform");
   }

   std::vector<StageInfo> stages;
   FormulaIds formula_ids;

   for (const json::Value& given : entries)
   {
      std::string place = message(where, ": stages[", stages.size(), "]");
      const json::Object& entry = check_keys(given, kStageKeys, place);
      StageInfo made = stage(entry, stages, stats, ruleset, ruleset_name, formula_ids, place, texts);

      if (made.stat != kNone8)
      {
         stats[static_cast<size_t>(made.stat)].stage = count_of(stages);
      }

      stages.push_back(std::move(made));
   }

   return stages;
}

int stage_of_kind(const std::vector<StageInfo>& stages, const std::string& kind)
{
   int index = place_of_first(stages, [&](const StageInfo& stage) { return stage.scale.kind == kind; });
   return index >= 0 ? index : kNone8;
}

int shared_stat_stage(const std::vector<StageInfo>& stages)
{
   int first = stage_of_kind(stages, kStatKind);

   if (first == kNone8)
   {
      return kNone8;
   }

   const StageScale& shared = at(stages, first).scale;
   bool is_shared = std::ranges::all_of(stages, [&](const StageInfo& stage)
   {
      const StageScale& scale = stage.scale;
      return scale.kind != kStatKind ||
             (scale.range == shared.range && scale.formula == shared.formula && scale.table == shared.table);
   });
   return is_shared ? first : kNone8;
}

std::vector<CategoryInfo> compile_categories(const json::Array& entries, const std::vector<StatInfo>& stats,
                                             const std::string& where)
{
   std::vector<std::string> usable = names_of_stats(stats, [](const StatInfo& one) { return !one.pool; });
   std::vector<CategoryInfo> categories;

   for (const json::Value& value : entries)
   {
      const json::Object& entry = object_in(value);
      std::string place = message(where, ": categories[", categories.size(), "] (", text_in(entry, "name"), ")");
      check_keys(entry, kCategoryKeys, place);

      if (entry.contains("offense") != entry.contains("defense"))
      {
         refuse(place, ": a damaging category names both offense and defense (neither: non-damaging)");
      }

      auto stat_of = [&](const char* key) -> int
      {
         if (!entry.contains(key))
         {
            return kNone8;
         }

         if (position(usable, entry.get(key)) < 0)
         {
            refuse(place, ".", key, ": one of ", join(usable, ", "), " (a stat other than the pool stat)");
         }

         return index_of(stats, entry.get(key));
      };

      int offense = stat_of("offense");
      categories.push_back({offense, stat_of("defense")});
   }

   return categories;
}

std::optional<std::vector<int>> compile_category_by_type(const json::Value& value, const json::Array& types,
                                                         const json::Array& category_entries,
                                                         const std::vector<CategoryInfo>& categories,
                                                         const std::string& where, const std::string& key)
{
   if (value.is_null())
   {
      return std::nullopt;
   }

   std::string place = where + ": " + key;
   const json::Object* given = value.object();

   if (given == nullptr)
   {
      refuse(place, ": an object of type name -> damaging category name");
   }

   auto name_in = [](const json::Object* entry) { return text_in(*entry, "name"); };
   std::vector<std::string> type_names = mapped(types.objects(), name_in);
   std::vector<std::string> category_names = mapped(category_entries.objects(), name_in);

   if (std::vector<std::string> unknown = without(given->keys(), type_names); !unknown.empty())
   {
      refuse(place, ": unknown type(s) ", join(unknown, ", "), " (types: ", join(type_names, ", "), ")");
   }

   if (std::vector<std::string> missing = without(type_names, given->keys()); !missing.empty())
   {
      refuse(place, ": every type names its category; missing ", join(missing, ", "));
   }

   return mapped(type_names, [&](const std::string& name)
   {
      int index = position(category_names, given->get(name));

      if (index < 0)
      {
         refuse(place, ".", name, ": one of ", join(category_names, ", "));
      }

      if (!at(categories, index).is_damaging())
      {
         refuse(place, ".", name, ": ", at(category_names, index),
                " is not a damaging category (one with offense and defense)");
      }

      return index;
   });
}

std::optional<std::vector<int>> compile_hit_category_by_type(const json::Value& value, const json::Array& types,
                                                             const json::Array& category_entries,
                                                             const std::vector<CategoryInfo>& categories,
                                                             const std::optional<std::vector<int>>& by_type,
                                                             const std::string& where)
{
   if (value.is_null())
   {
      return by_type;
   }

   if (by_type)
   {
      refuse(where, ": ", kHitCategoryKey, ": the structure's ", kCategoryByTypeKey,
             " already decides the category of every type (hit types too); leave one out");
   }

   return compile_category_by_type(value, types, category_entries, categories, where, kHitCategoryKey);
}

std::vector<TraitInfo> compile_traits(const json::Array& entries, const std::vector<StatInfo>& stats,
                                      const Ruleset& ruleset, const std::string& ruleset_name,
                                      const std::string& where, const BattleTexts& texts)
{
   std::vector<std::string> usable = names_of_stats(stats, [](const StatInfo& one) { return one.trait; });
   std::vector<TraitInfo> traits;

   for (const json::Value& entry : entries)
   {
      std::string place = message(where, ": traits[", traits.size(), "]");
      traits.push_back(trait(check_keys(entry, kTraitKeys, place), stats, usable, place, texts));
   }

   auto given = ruleset.inputs.find("trait_pct");
   Bounds range = given != ruleset.inputs.end() ? given->second : Bounds{kPercent, kPercent};

   for (const TraitInfo& one : traits)
   {
      std::vector<int> needed = one.percent;
      needed.push_back(kPercent);

      for (int percent : needed)
      {
         if (range.clamp(percent) != percent)
         {
            refuse(ruleset_name, ": input trait_pct range ", range.text(), " must include ", percent);
         }
      }
   }

   return traits;
}

int index_of(const std::vector<StatInfo>& stats, const json::Value& name)
{
   return position(mapped(stats, &StatInfo::name), name);
}

} // namespace stat_compiler

} // namespace jasper::battles
