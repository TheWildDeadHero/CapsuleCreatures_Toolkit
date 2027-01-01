/// @file
/// See transformation.h.
#include "battles/structure/transformation.h"

#include <algorithm>

#include "battles/follower.h"
#include "battles/structure/formulas.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/record.h"
#include "battles/structure/species_fields.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/battles/when_scope.h"
#include "text.h"

namespace jasper::battle_edits::transformation
{

namespace
{

using battles::GrowthCompiler;

constexpr const char* kItemUse = "item_use";
constexpr int kMostContexts = 8;
constexpr int64_t kHighestTraining = battles::kU8Max;

const std::vector<std::string> kTrainingParts = {kGain, kStatCap, kTotalCap, kPoint};

void compile(const BattleProject& project)
{
   CompiledLayout made = record::compile(project);

   if (!made.layout)
   {
      throw ManifestError(*made.problem);
   }

   json::Value given = project.data_of(kKey).child(kKey) != nullptr ? project.data_of(kKey).get(kKey) : json::Value();
   GrowthCompiler::compile_transformation(manifests::strip(given), *made.layout, "structure");
}

void kept_compiling(const BattleProject& project, const std::function<void()>& change)
{
   battle_edits::guarded(project, change, [&] { compile(project); });
}

json::Object& live(const BattleProject& project)
{
   return project.live(kKey).child_or_new(kKey);
}

/// Takes the section away when it says nothing.
void tidy(const BattleProject& project)
{
   json::Object& data = project.live(kKey);

   if (data.child(kKey) != nullptr && data.child(kKey)->empty())
   {
      data.remove(kKey);
   }
}

void set(const BattleProject& project, const std::string& key, const json::Value& value)
{
   kept_compiling(project, [&]
   {
      put(live(project), key, value);
      tidy(project);
   });
}

void check_context(const BattleProject& project, const std::string& name)
{
   if (named(section(project), kContexts, name) == nullptr)
   {
      deny("no context value ", json::repr(name), " (context values: ", or_none(names(section(project), kContexts)),
           ")");
   }
}

const json::Object* training_given(const BattleProject& project)
{
   return project.data_of(kTraining).child(kTraining);
}

const json::Object& needed_training(const BattleProject& project)
{
   const json::Object* given = training_given(project);

   if (given == nullptr)
   {
      deny("the structure has no training (enable it first)");
   }

   return *given;
}

json::Object& edit_training(const BattleProject& project)
{
   return *project.live(kTraining).edit_child(kTraining);
}

/// The ends of a range from what was typed.
json::Array range_of(const json::Array& given)
{
   json::Array made;

   for (const json::Value& end : given)
   {
      std::optional<int64_t> number = end.integer() != nullptr ? std::optional(*end.integer())
                                      : end.text() != nullptr ? written_number(*end.text()) : std::nullopt;

      if (!number)
      {
         deny("range: two whole numbers lo,hi (got ", json::repr(given), ")");
      }

      made.add(*number);
   }

   return made;
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

const std::vector<std::string>& cancellable()
{
   static const std::vector<std::string> kCancellable = without(battles::WhenScope::triggers(), {kItemUse});
   return kCancellable;
}

const json::Object& section(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object* given = project.data_of(kKey).child(kKey);
   return given != nullptr ? *given : kNothing;
}

bool learns(const BattleProject& project)
{
   return !(section(project).get(kLearn) == json::Value(false));
}

std::vector<ContextRow> contexts(const BattleProject& project)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;
   std::vector<std::pair<std::string, std::set<std::string>>> rules;

   if (battle)
   {
      for (const battles::GrowthRule& rule : battle->growth_rules.rules)
      {
         rules.emplace_back(rule.owner, rule.tree.used_inputs());
      }

      for (const battles::ValueExpression& one : battle->combine.expressions)
      {
         rules.emplace_back("combine_methods: " + one.owner, one.tree.used_inputs());
      }
   }

   const json::Array* list = section(project).array(kContexts);
   std::vector<ContextRow> found;

   for (size_t i = 0; list != nullptr && i < list->size(); i++)
   {
      const json::Object* given = (*list)[i].object();

      if (given == nullptr || !has_name(*given))
      {
         continue;
      }

      std::string name = given->text_or(kName, "");
      std::vector<std::string> values = given->texts(kValues);
      auto [low, high] = pair_of(given->get(kRange))
                            .value_or(std::pair(int64_t{0}, std::max(int64_t{0}, int64_t{count_of(values)} - 1)));
      json::Value stated = given->get(kDefault, low);
      int64_t usual = stated.integer() != nullptr ? *stated.integer() : low;

      if (stated.text() != nullptr && contains(values, *stated.text()))
      {
         usual = index_of(values, *stated.text());
      }

      std::vector<std::string> readers;

      for (const auto& [owner, used] : rules)
      {
         if (used.contains(name))
         {
            readers.push_back(owner);
         }
      }

      found.push_back({static_cast<int>(i), name, values, low, high, usual, name == kClock, readers});
   }

   return found;
}

std::vector<std::string> form_role_choices(const BattleProject& project)
{
   return mapped(kept(record::rows(project), [](const RoleRow& row)
   {
      return row.is_custom && row.count == 1;
   }), &RoleRow::name);
}

std::optional<json::Object> training(const BattleProject& project)
{
   if (training_given(project) == nullptr)
   {
      return std::nullopt;
   }

   json::Object row = *training_given(project);
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;

   if (battle && battle->growth_rules.training)
   {
      row.set(kStatCap, battle->growth_rules.training->stat_cap);
      row.set(kTotalCap, battle->growth_rules.training->total_cap);
   }

   return row;
}

int64_t stat_cap_max(const BattleProject& project)
{
   std::vector<RoleRow> all = record::rows(project);
   auto found = std::ranges::find(all, GrowthCompiler::kTrainingRole, &RoleRow::name);
   return found == all.end() || !found->width ? 0 : std::min((int64_t{1} << *found->width) - 1, kHighestTraining);
}

std::vector<std::string> gain_formulas(const BattleProject& project)
{
   return kept(formulas::named(project), [&](const std::string& name)
   {
      std::optional<std::vector<std::string>> arguments = formulas::arguments_of(project, name);
      return arguments && arguments->size() == GrowthCompiler::gain_arguments().size();
   });
}

std::vector<std::string> training_points(const BattleProject& project)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;
   return battle ? mapped(battle->ruleset.points, [](const auto& one) { return one.first; })
                 : std::vector<std::string>();
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set_cancel(const BattleProject& project, const std::vector<std::string>& triggers)
{
   for (const std::string& one : without(triggers, cancellable()))
   {
      deny("cancel: triggers among ", join(cancellable(), ", "), " (got ", json::repr(one),
           "; an item's own logic transforms or fails)");
   }

   set(project, kCancel, triggers.empty() ? json::Value() : json::Value(json::Array::of(triggers)));
}

void set_blocked(const BattleProject& project, const std::string& condition)
{
   set(project, kBlocked, is_filled(condition) ? json::Value(trimmed(condition)) : json::Value());
}

void set_learn(const BattleProject& project, std::optional<bool> learn)
{
   set(project, kLearn, learn ? json::Value(*learn) : json::Value());
}

void set_form_role(const BattleProject& project, const std::optional<std::string>& role)
{
   std::vector<std::string> choices = form_role_choices(project);

   if (role && !contains(choices, *role))
   {
      deny("form_role: a custom role of one element (", or_none(choices), ")");
   }

   set(project, kFormRole, role ? json::Value(*role) : json::Value());
}

void add_context(const BattleProject& project, const NewContext& wanted)
{
   const json::Array* given = section(project).array(kContexts);

   if (given != nullptr && static_cast<int>(given->size()) >= kMostContexts)
   {
      deny("at most ", kMostContexts, " context values (the engine's limit)");
   }

   json::Object one = {{kName, trimmed(wanted.name)}};

   if (!wanted.values.empty())
   {
      one.set(kValues, json::Array::of(wanted.values));
   }

   if (wanted.range)
   {
      json::Array range;
      range.add(wanted.range->first);
      range.add(wanted.range->second);
      one.set(kRange, std::move(range));
   }

   put(one, kDefault, wanted.usual);
   kept_compiling(project, [&] { live(project).array_or_new(kContexts).add(one); });
}

void remove_context(const BattleProject& project, const std::string& name)
{
   check_context(project, name);
   std::vector<ContextRow> rows = contexts(project);
   std::vector<std::string> readers = std::ranges::find(rows, name, &ContextRow::name)->readers;

   if (!readers.empty())
   {
      deny(json::repr(name), " is read by ", join(readers, ", "), ": change those rules first");
   }

   kept_compiling(project, [&]
   {
      json::Array& list = *live(project).edit_array(kContexts);
      list.remove_at(static_cast<size_t>(place_of_named(list, name)));

      if (list.empty())
      {
         live(project).remove(kContexts);
      }

      tidy(project);
   });
}

void set_context(const BattleProject& project, const std::string& name, const std::string& part, json::Value value)
{
   check_context(project, name);

   if (part != kDefault && value.text() != nullptr)
   {
      value = json::Array::of(asked::names(*value.text()));
   }

   if (part == kRange && value.array() != nullptr && !value.array()->empty())
   {
      value = range_of(*value.array());
   }

   bool is_nothing = value.array() != nullptr && value.array()->empty();
   kept_compiling(project, [&]
   {
      put(*edit_named(live(project), kContexts, name), part, is_nothing ? json::Value() : value);
   });
}

void enable_training(const BattleProject& project, const std::string& gain)
{
   if (training_given(project) != nullptr)
   {
      deny("the structure already has training (set its gain instead)");
   }

   kept_compiling(project, [&] { project.live(kTraining).set(kTraining, json::Object{{kGain, gain}}); });
}

void disable_training(const BattleProject& project)
{
   kept_compiling(project, [&] { project.live(kTraining).remove(kTraining); });
}

void set_training(const BattleProject& project, const std::string& part, const json::Value& value)
{
   needed_training(project);

   if (!contains(kTrainingParts, part))
   {
      deny("a training field is one of ", join(kTrainingParts, ", "), " (got ", json::repr(part), ")");
   }

   kept_compiling(project, [&] { put(edit_training(project), part, value); });
}

void set_yield(const BattleProject& project, const std::string& stat, const std::optional<std::string>& field)
{
   const json::Object& given = needed_training(project);
   std::vector<std::string> all = stats::names(project);

   if (!contains(all, stat))
   {
      deny("no stat ", json::repr(stat), " (", join(all, ", "), ")");
   }

   if (field && !contains(species_fields::names(project), *field))
   {
      deny("no species field ", json::repr(*field), " (Structure > Species fields)");
   }

   json::Object yields = given.child(kYields) != nullptr ? *given.child(kYields) : json::Object();
   json::Object ordered;
   put(yields, stat, field);

   for (const std::string& one : all)
   {
      if (yields.contains(one))
      {
         ordered.set(one, yields.get(one));
      }
   }

   kept_compiling(project, [&]
   {
      put(edit_training(project), kYields, ordered.empty() ? json::Value() : json::Value(ordered));
   });
}

std::optional<std::string> value_moves(const BattleProject& project, const std::string& name,
                                       const std::string& values)
{
   std::vector<std::string> now = asked::names(values);
   std::vector<ContextRow> rows = contexts(project);
   auto row = std::ranges::find(rows, name, &ContextRow::name);

   if (row == rows.end())
   {
      return std::nullopt;
   }

   std::vector<std::string> moved;
   std::vector<std::string> gone;

   for (int i = 0; i < count_of(row->values); i++)
   {
      const std::string& value = at(row->values, i);
      int place = index_of(now, value);

      if (place < 0)
      {
         gone.push_back(json::repr(value));
      }
      else if (place != i)
      {
         moved.push_back(message(json::repr(value), " ", i, " -> ", place));
      }
   }

   std::vector<std::string> parts;

   if (!moved.empty())
   {
      parts.push_back("moved: " + join(moved, ", "));
   }

   if (!gone.empty())
   {
      parts.push_back("gone: " + join(gone, ", "));
   }

   return parts.empty() ? std::nullopt
                        : std::optional(message(name, "'s values are numbered by position, and the game's port answers "
                                                "with numbers: ", join(parts, "; "),
                                                " (the game's code and saved variables keep the old numbers)"));
}

int follow_field(const BattleProject& project, const std::string& old, const NewName& name)
{
   const json::Object* given = training_given(project);

   if (given == nullptr || given->child(kYields) == nullptr)
   {
      return 0;
   }

   Follower follower(old, name);
   json::Object& yields = *edit_training(project).edit_child(kYields);

   for (const std::string& stat : yields.keys())
   {
      follower.follow(&yields, stat, stat);
   }

   return count_of(follower.found);
}

bool follow_role(const BattleProject& project, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   follower.follow(project.live(kKey).edit_child(kKey), kFormRole, "");
   return !follower.found.empty();
}

} // namespace jasper::battle_edits::transformation
