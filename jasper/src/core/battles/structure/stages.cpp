/// @file
/// See stages.h.
#include "battles/structure/stages.h"

#include <algorithm>
#include <array>
#include <cstdio>

#include "battles/logic/logic_references.h"
#include "battles/structure/formulas.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/stat_compiler.h"
#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/ruleset_limits.h"
#include "text.h"

namespace jasper::battle_edits::stages
{

namespace
{

using ruleset_limits::kStageLimit;

constexpr const char* kKind = "kind";
constexpr const char* kRange = "range";

using Range = std::pair<int64_t, int64_t>;

constexpr Range kUsualRange = {-6, 6};
constexpr Range kUsualCritRange = {0, 4};

std::vector<const json::Object*> all(const BattleProject& project)
{
   return project.data_of(kKey).objects(kKey);
}

std::optional<std::string> text_in(const json::Object& one, const char* key)
{
   const std::string* text = one.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

json::Array& live(const BattleProject& project)
{
   return project.live(kKey).array_or_new(kKey);
}

/// The place of a stage in the list; -1 without one.
int place_of_stage(const json::Array& list, const std::string& name)
{
   for (size_t i = 0; i < list.size(); i++)
   {
      if (list[i].object() != nullptr && name_of(*list[i].object()) == name)
      {
         return static_cast<int>(i);
      }
   }

   return -1;
}

/// The place of a stage; throws DocumentError without one.
int needed(const BattleProject& project, const std::string& name)
{
   const json::Array* list = project.data_of(kKey).array(kKey);
   int place = list != nullptr ? place_of_stage(*list, name) : -1;

   if (place < 0)
   {
      deny("no stage ", json::repr(name), " (stages: ", or_none(names(project.data_of(kKey))), ")");
   }

   return place;
}

const json::Object& entry(const BattleProject& project, const std::string& name)
{
   int place = needed(project, name);
   return *(*project.data_of(kKey).array(kKey))[static_cast<size_t>(place)].object();
}

json::Object& edit_entry(const BattleProject& project, const std::string& name)
{
   int place = needed(project, name);
   return *edit_object_at(live(project), place);
}

/// A new stat's stage is like the others' when they are all alike.
std::optional<StageRow> shared(const std::vector<StageRow>& rows)
{
   std::vector<StageRow> stats = kept(rows, [](const StageRow& row) { return row.kind == kStat; });
   bool are_alike = !stats.empty() && std::ranges::all_of(stats, [&](const StageRow& row)
   {
      return row.range == stats[0].range && row.formula == stats[0].formula && row.table == stats[0].table;
   });
   return are_alike ? std::optional(stats[0]) : std::nullopt;
}

json::Array blank_table(const std::optional<std::string>& kind, int64_t low, int64_t high)
{
   json::Value entry = kind == kCrit ? json::Value("0/1") : json::Value(json::Array({1, 1}));
   return json::Array::repeat(entry, static_cast<size_t>(high - low + 1));
}

void put_name(json::Object& one, const std::string& name)
{
   if (kind_of(one) == kStat && one.get(kStat).is(name))
   {
      one.remove(kName);
   }
   else
   {
      put_first(one, kName, name);
   }
}

/// A number without signs in a text with spaces around it, or -1.
int64_t number_in(const std::string& text)
{
   constexpr int kDecimal = 10;
   std::string given = trimmed(text);
   bool is_number = !given.empty() && std::ranges::all_of(given, [](char c) { return c >= '0' && c <= '9'; });
   return is_number ? whole_number(given, kDecimal).value_or(-1) : -1;
}

json::Value parse_entry(const std::string& text, const std::optional<std::string>& kind)
{
   auto [first, second] = split_once(text, '/');
   int64_t number = number_in(first);
   int64_t of = number >= 0 ? number_in(second) : -1;

   if (kind == kCrit)
   {
      if (number < 0 || of < 1 || number > of)
      {
         deny("crit odds are n/m with 0 <= n <= m and m >= 1 (got ", json::repr(text), ")");
      }

      return message(number, "/", of);
   }

   if (number < 1 || of < 1)
   {
      deny("a stage multiplier is num/den with both at least 1 (got ", json::repr(text), ")");
   }

   return json::Array({number, of});
}

Range check_range(const json::Value& value)
{
   std::optional<Range> range = pair_of(value);

   if (!range || range->first < -kStageLimit || range->first > 0 || range->second < 0 || range->second > kStageLimit)
   {
      deny("a stage range is [lo, hi] with -", kStageLimit, " <= lo <= 0 <= hi <= ", kStageLimit, " (got ",
           json::repr(value), ")");
   }

   return *range;
}

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a stage name is a lower-case identifier (got ", json::repr(name), ")");
   }

   if (given != current && contains(names(project.data_of(kKey)), given))
   {
      deny("there is already a stage ", json::repr(given));
   }

   return given;
}

/// Checks that a stat can have a stage. @param current  the stage it is for, if it is there already
void check_stat(const BattleProject& project, const std::optional<std::string>& stat,
                const json::Object* current)
{
   std::vector<std::string> allowed = stats::damage_stats(project);

   if (!stat || !contains(allowed, *stat))
   {
      deny("a stat's stage names a stat other than the pool stat (", join(allowed, ", "), "; got ", quoted(stat), ")");
   }

   const json::Object* held = of_stat(project, stat);

   if (held != nullptr && held != current)
   {
      deny(*stat, " already has a stage (", name_of(*held).value_or(""), ")");
   }
}

std::string hundredths(double number)
{
   constexpr size_t kLongest = 64;
   std::array<char, kLongest> text = {};
   std::snprintf(text.data(), text.size(), "%.2f", number);
   return text.data();
}

/// How a stage scales at one of its steps, for people.
std::string how_at(const StageScale& scale, size_t at)
{
   if (scale.odds)
   {
      const Ratio& odds = (*scale.odds)[at];
      return message(odds.number, "/", odds.of);
   }

   if (scale.table)
   {
      const Ratio& ratio = (*scale.table)[at];
      return message("x", hundredths(static_cast<double>(ratio.number) / static_cast<double>(ratio.of)), " (",
                     ratio.number, "/", ratio.of, ")");
   }

   return scale.formula ? "formula " + *scale.formula : "x1";
}

} // namespace

const std::vector<std::string>& modes()
{
   static const std::vector<std::string> kModes = {kTable, kFormula, kNone};
   return kModes;
}

// -- Reading ----------------------------------------------------------------------------------------------------------

std::vector<std::string> names(const json::Object& data)
{
   std::vector<std::string> found;

   for (const json::Object* one : data.objects(kKey))
   {
      if (std::optional<std::string> name = name_of(*one))
      {
         found.push_back(*name);
      }
   }

   return found;
}

int most(const std::vector<std::string>& targets)
{
   // One of every kind but "stat", and one of every stat but the pool.
   return count_of(battles::stat_compiler::stage_kinds()) - 1 + stats::most(targets) - 1;
}

std::optional<std::string> kind_of(const json::Object& one)
{
   return one.contains(kKind) ? text_in(one, kKind) : one.contains(kStat) ? std::optional(kStat) : std::nullopt;
}

std::optional<std::string> name_of(const json::Object& one)
{
   return one.contains(kName) ? text_in(one, kName) : kind_of(one) == kStat ? text_in(one, kStat) : std::nullopt;
}

const json::Object* of_stat(const BattleProject& project, const std::optional<std::string>& stat)
{
   for (const json::Object* one : all(project))
   {
      if (kind_of(*one) == kStat && text_in(*one, kStat) == stat)
      {
         return one;
      }
   }

   return nullptr;
}

std::vector<StageRow> rows(const BattleProject& project)
{
   std::vector<StageRow> found;

   for (const json::Object* one : all(project))
   {
      std::optional<std::string> kind = kind_of(*one);
      std::optional<std::string> name = name_of(*one);
      std::optional<std::string> stat = kind == kStat ? text_in(*one, kStat) : std::nullopt;
      const json::Object* of = stat ? named(project.data_of(stats::kKey), stats::kKey, *stat) : nullptr;
      std::optional<std::string> usual = of != nullptr ? of->text_or(kLabel, *stat) : name;
      std::optional<std::string> label = text_in(*one, kLabel);
      const json::Array* table = one->array(kTable);
      found.push_back({count_of(found), name, one->contains(kName), kind, stat, label ? label : usual,
                       one->contains(kLabel), pair_of(one->get(kRange)),
                       one->contains(kTable) ? kTable : one->get(kFormula).is_null() ? kNone : kFormula,
                       table != nullptr ? std::optional(*table) : std::nullopt, text_in(*one, kFormula)});
   }

   return found;
}

std::vector<std::string> formula_choices(const BattleProject& project)
{
   constexpr size_t kInputs = 2;
   return kept(formulas::named(project), [&](const std::string& name)
   {
      std::optional<std::vector<std::string>> arguments = formulas::arguments_of(project, name);
      return arguments && arguments->size() == kInputs;
   });
}

std::string entry_text(const json::Value& value)
{
   constexpr size_t kPair = 2;
   const json::Array* pair = value.array();
   return pair != nullptr && pair->size() == kPair
             ? message(battles::shown((*pair)[0]), "/", battles::shown((*pair)[1]))
             : battles::shown(value);
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const NewStage& wanted, const std::vector<std::string>& targets)
{
   const std::vector<std::string>& kinds = battles::stat_compiler::stage_kinds();

   if (!contains(kinds, wanted.kind))
   {
      deny("a stage kind is one of ", join(kinds, ", "), " (got ", json::repr(wanted.kind), ")");
   }

   std::vector<StageRow> before = rows(project);

   if (count_of(before) >= most(targets))
   {
      deny("at most ", most(targets), " stages on ", targets.empty() ? "the default targets" : join(targets, ", "));
   }

   json::Object one;
   std::optional<StageRow> model;

   if (wanted.kind == kStat)
   {
      check_stat(project, wanted.stat, nullptr);
      one.set(kStat, *wanted.stat);
      model = shared(before);
   }
   else
   {
      if (wanted.stat)
      {
         deny("only a stage of kind stat names a stat");
      }

      if (std::ranges::any_of(before, [&](const StageRow& row) { return row.kind == wanted.kind; }))
      {
         deny("there is already a stage of kind ", wanted.kind, " (at most one)");
      }

      one.set(kKind, wanted.kind);
   }

   std::string usual = wanted.stat.value_or(wanted.kind);
   std::string name = check_name(project, wanted.name.value_or(usual), std::nullopt);

   if (wanted.kind != kStat || name != wanted.stat)
   {
      put_first(one, kName, name);
   }

   if (wanted.label)
   {
      if (!is_filled(*wanted.label))
      {
         deny("a stage label can't be empty");
      }

      one.set(kLabel, trimmed(*wanted.label));
   }

   Range range = wanted.range ? check_range(json::Array({wanted.range->first, wanted.range->second}))
                 : model && model->range ? *model->range : wanted.kind == kCrit ? kUsualCritRange : kUsualRange;
   one.set(kRange, json::Array({range.first, range.second}));

   if (model && model->table && !wanted.range)
   {
      one.set(kTable, *model->table);
   }
   else if (model && model->formula)
   {
      one.set(kFormula, *model->formula);
   }
   else if (wanted.kind == kCrit)
   {
      one.set(kTable, blank_table(wanted.kind, range.first, range.second));
   }

   insert_entry(live(project), std::move(one), wanted.at);
}

void remove(const BattleProject& project, const std::string& name)
{
   int place = needed(project, name);

   if (std::vector<std::string> found = logic_references::users(project, kKey, name); !found.empty())
   {
      deny("stage ", json::repr(name), " is still used by: ", users_text(found));
   }

   std::optional<std::string> before = ruleset_problem(project);
   live(project).remove_at(static_cast<size_t>(place));
   check_ruleset_kept(project, "stage " + json::repr(name), before);
}

void move(const BattleProject& project, const std::string& name, int by)
{
   int place = needed(project, name);
   move_entry(live(project), place, by);
}

int rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   needed(project, old);
   std::string now = check_name(project, name, old);

   if (now == old)
   {
      return 0;
   }

   int count = count_of(logic_references::per_owner(logic_references::follow(project, {kKey}, old, now)));
   put_name(edit_entry(project, old), now);
   return count;
}

void set_label(const BattleProject& project, const std::string& name, const std::optional<std::string>& label)
{
   needed(project, name);

   if (label && !is_filled(*label))
   {
      deny("a stage label can't be empty (None puts the default back)");
   }

   put(edit_entry(project, name), kLabel, label ? std::optional(trimmed(*label)) : std::nullopt);
}

void set_stat(const BattleProject& project, const std::string& name, const std::string& stat)
{
   const json::Object& held = entry(project, name);

   if (kind_of(held) != kStat)
   {
      deny("only a stage of kind stat names a stat");
   }

   check_stat(project, stat, &held);
   json::Object& one = edit_entry(project, name);
   bool is_named = one.contains(kName);
   one.set(kStat, stat);

   if (!is_named)
   {
      put_name(one, name);
   }
}

void set_range(const BattleProject& project, const std::string& name, int64_t low, int64_t high)
{
   needed(project, name);
   check_range(json::Array({low, high}));
   json::Object& one = edit_entry(project, name);

   if (one.contains(kTable))
   {
      const json::Array* old = one.array(kTable);
      const json::Array* range = one.array(kRange);
      bool has_start = range != nullptr && !range->empty() && (*range)[0].integer() != nullptr;
      int64_t old_low = has_start ? *(*range)[0].integer() : low;
      json::Array table = blank_table(kind_of(one), low, high);

      for (size_t i = 0; old != nullptr && i < table.size(); i++)
      {
         int64_t at = low + static_cast<int64_t>(i) - old_low;

         if (at >= 0 && at < static_cast<int64_t>(old->size()))
         {
            table.edit(i) = (*old)[static_cast<size_t>(at)];
         }
      }

      one.set(kTable, std::move(table));
   }

   one.set(kRange, json::Array({low, high}));
}

void set_mode(const BattleProject& project, const std::string& name, const std::string& mode,
              const std::optional<std::string>& formula)
{
   needed(project, name);
   json::Object& one = edit_entry(project, name);

   if (mode == kTable)
   {
      if (!one.contains(kTable))
      {
         auto [low, high] = check_range(one.get(kRange));
         one.set(kTable, blank_table(kind_of(one), low, high));
      }

      one.remove(kFormula);
   }
   else if (mode == kFormula)
   {
      if (kind_of(one) == kCrit)
      {
         deny("the crit stage takes odds (a table), not a formula");
      }

      if (!formula || !is_filled(*formula))
      {
         deny("name the formula (a named ruleset formula of two arguments)");
      }

      one.set(kFormula, trimmed(*formula));
      one.remove(kTable);
   }
   else if (mode == kNone)
   {
      one.remove(kTable);
      one.remove(kFormula);
   }
   else
   {
      deny("a stage scales by one of ", join(modes(), ", "), " (got ", json::repr(mode), ")");
   }
}

void set_entry(const BattleProject& project, const std::string& name, int64_t stage, const std::string& text)
{
   const json::Object& one = entry(project, name);
   auto [low, high] = check_range(one.get(kRange));

   if (stage < low || stage > high)
   {
      deny(name, "'s stages run from ", low, " to ", high, " (got ", stage, ")");
   }

   json::Value value = parse_entry(text, kind_of(one));
   auto place = static_cast<size_t>(stage - low);
   set_mode(project, name, kTable);
   json::Array* table = edit_entry(project, name).edit_array(kTable);

   if (table == nullptr || place >= table->size())
   {
      deny(name, "'s table has no entry for stage ", stage);
   }

   table->edit(place) = value;
}

void rename_stat(const BattleProject& project, const std::string& old, const std::string& name)
{
   for (json::Object* one : edit_objects(project.live(kKey), kKey))
   {
      if (kind_of(*one) == kStat && one->get(kStat).is(old))
      {
         bool follows = name_of(*one) == old;
         one->set(kStat, name);

         if (follows)
         {
            one->remove(kName);
         }

         return;
      }
   }
}

void drop_stat(const BattleProject& project, const std::string& stat)
{
   const json::Object* held = of_stat(project, stat);

   if (held != nullptr)
   {
      const json::Array& list = *project.data_of(kKey).array(kKey);
      int place = place_of_first(list, [&](const json::Value& one) { return one.object() == held; });
      live(project).remove_at(static_cast<size_t>(place));
   }
}

int next_stat_index(const BattleProject& project)
{
   std::vector<StageRow> stages = rows(project);

   for (size_t i = stages.size(); i-- > 0;)
   {
      if (stages[i].kind == kStat)
      {
         return stages[i].index + 1;
      }
   }

   return count_of(stages);
}

std::vector<StagePreview> preview(const BattleProject& project, const std::string& name, int64_t value)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compiled();
   int index = place_of_first(battle->stages, [&](const battles::StageInfo& one) { return one.name == name; });

   if (index < 0)
   {
      deny("no stage ", json::repr(name));
   }

   const StageScale& scale = at(battle->stages, index).scale;
   std::vector<StagePreview> found;

   for (int64_t stage = scale.range.low; stage <= scale.range.high; stage++)
   {
      auto place = static_cast<size_t>(stage - scale.range.low);
      std::string result;

      if (scale.odds)
      {
         const Ratio& odds = (*scale.odds)[place];
         result = hundredths(static_cast<double>(odds.number) * battles::kPercent / static_cast<double>(odds.of)) +
                  " %";
      }
      else
      {
         result = std::to_string(formula_math::stage_value(battle->pipelines.scope(), index, value, stage));
      }

      found.push_back({static_cast<int>(stage), how_at(scale, place), result});
   }

   return found;
}

} // namespace jasper::battle_edits::stages
