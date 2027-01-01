/// @file
/// See resources.h.
#include "battles/structure/resources.h"

#include <algorithm>
#include <set>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/follower.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/formulas.h"
#include "battles/structure/generation.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/record.h"
#include "battles/structure/stats.h"
#include "battles/structure/structure_words.h"
#include "battles/structure/transformation.h"
#include "battles/structure/turn.h"
#include "battles/targets.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/resource_checks.h"
#include "compilers/battles/stat_compiler.h"
#include "compilers/battles/turn_compiler.h"
#include "text.h"

namespace jasper::battle_edits
{

bool ResourceRow::is_of_moves() const
{
   return scope == resources::kMove;
}

namespace resources
{

namespace
{

using battle_kinds::kMoves;
using battles::ResourceCompiler;
using battles::ResourceInfo;

constexpr const char* kCosts = "cost";
constexpr const char* kRules = "rules";
constexpr const char* kFallback = "fallback_move";
constexpr int64_t kMovePoolBits = 8;
constexpr int64_t kBattlerPoolBits = 16;

const std::vector<std::string> kMoveOnly = {kBase, kMax, kRaises};
const std::vector<std::string> kKeyOrder = {
   kName, kLabel, kScope, kStat, kBase, kMax, kRaises, kPersist, kEmpty, kRegen,
};

std::vector<const json::Object*> listed(const BattleProject& project)
{
   return project.data_of(kKey).objects(kKey);
}

std::vector<const json::Object*> moves(const BattleProject& project)
{
   return project.data_of(kMoves).objects(kMoves);
}

json::Object& edit_entry(const BattleProject& project, const std::string& name)
{
   return *edit_named(project.live(kKey), kKey, name);
}

/// Changes each move.
void each_move(const BattleProject& project, const std::function<void(json::Object&)>& change)
{
   for (json::Object* one : edit_objects(project.live(kMoves), kMoves))
   {
      change(*one);
   }
}

bool is_nothing(const json::Value& amount)
{
   return amount.is_null() || amount == json::Value(0);
}

std::vector<std::string> payers(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> found;

   for (const json::Object* move : moves(project))
   {
      const json::Object* cost = move->child(kCosts);

      if (cost != nullptr && cost->contains(name))
      {
         found.push_back("move " + battles::shown(move->get(kName)));
      }
   }

   return found;
}

/// What a move costs that states nothing.
json::Object default_cost(const BattleProject& project)
{
   json::Object made;

   for (const std::string& name : names(project, kMove))
   {
      made.set(name, ResourceCompiler::kDefaultCost);
   }

   return made;
}

bool is_same(const json::Object& one, const json::Object& other)
{
   return one.size() == other.size() && std::ranges::all_of(one.keys(), [&](const std::string& key)
   {
      return other.contains(key) && one.get(key) == other.get(key);
   });
}

void kept_compiling(const BattleProject& project, const std::function<void()>& change)
{
   battle_edits::guarded(project, change, [&] { compile(project); });
}

/// The first stat that is no resource's maximum yet.
std::optional<std::string> free_stat(const BattleProject& project)
{
   std::optional<std::string> pool = stats::pool_stat(project);
   std::vector<std::string> used;

   for (const json::Object* one : listed(project))
   {
      used.push_back(one->text_or(kStat, ""));
   }

   for (const std::string& name : stats::names(project))
   {
      if (!contains(used, name) && name != pool)
      {
         return name;
      }
   }

   return std::nullopt;
}

/// Gives every move the base; a former field's values move over, in their place.
void set_bases(const BattleProject& project, const std::string& field, const std::optional<std::string>& old,
               bool fills = true)
{
   each_move(project, [&](json::Object& move)
   {
      if (old && move.contains(*old))
      {
         rename_key(move, *old, field);
      }
      else if (fills && !move.contains(field))
      {
         move.set(field, battle_kinds::kNewResourceBase);
      }
   });
}

void put_in_order(json::Object& one)
{
   for (auto key = kKeyOrder.rbegin(); key != kKeyOrder.rend(); ++key)
   {
      if (one.contains(*key))
      {
         put_first(one, *key, json::Value(one.get(*key)));
      }
   }
}

// -- Checks -----------------------------------------------------------------------------------------------------------

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a resource name is a lower-case identifier (got ", json::repr(given), ")");
   }

   if (given != current && contains(names(project), given))
   {
      deny("there is already a resource ", json::repr(given));
   }

   return given;
}

std::string check_base(const BattleProject& project, const std::string& field,
                       const std::optional<std::string>& current)
{
   std::string given = trimmed(field);
   const auto& own = ResourceCompiler::move_fields();

   if (!battles::is_identifier(given) || own.contains(given) || given == kEditor)
   {
      std::set<std::string> shown(own.begin(), own.end());
      shown.erase(kEditor);
      deny("a base is a move field: a lower-case identifier that is none of the move's own fields (",
           join(std::vector<std::string>(shown.begin(), shown.end()), ", "), "); got ", json::repr(given));
   }

   for (const json::Object* one : listed(project))
   {
      if (one->get(kBase).is(given) && text_in(*one, kName) != current && !one->get(kName).is_null())
      {
         deny("the resource ", json::repr(one->get(kName)), " reads the move field ", json::repr(given), " already");
      }
   }

   return given;
}

void check_stat(const BattleProject& project, const json::Object& one, const std::string& name,
                const json::Value& stat)
{
   std::vector<std::string> all = stats::names(project);

   if (stat.text() == nullptr || !contains(all, *stat.text()))
   {
      deny("stat: one of ", join(all, ", "));
   }

   std::optional<std::string> pool = stats::pool_stat(project);

   if (one.get(kEmpty).is(kFaint) && *stat.text() != pool)
   {
      deny(name, " is the faint resource: its maximum is the pool stat (", pool.value_or(""), ")");
   }
}

std::string check_formula(const BattleProject& project, const json::Value& name, const std::string& use)
{
   std::vector<std::string> choices = formula_choices(project);

   if (name.text() == nullptr || !contains(choices, *name.text()))
   {
      deny("a ", use, " formula is a named formula of the ruleset with \"args\" (",
           join(ResourceCompiler::formula_arguments(use), ", "), "); named formulas of two args: ", or_none(choices));
   }

   return *name.text();
}

json::Value check_amount(const BattleProject& project, json::Value value, const std::string& use, int64_t low,
                         int64_t high)
{
   if (value.text() != nullptr)
   {
      std::string text = trimmed(*value.text());
      std::optional<int64_t> parsed = written_number(text);

      if (!parsed)
      {
         return check_formula(project, text, use);
      }

      value = *parsed;
   }

   if (value.integer() == nullptr || *value.integer() < low || *value.integer() > high)
   {
      deny("a ", use, " amount is a whole number from ", low, " to ", high, " or a named formula (got ",
           json::repr(value), ")");
   }

   return value;
}

void check_role(const BattleProject& project, const json::Object& one, const std::string& key,
                const json::Value& role)
{
   std::optional<std::string> name = text_in(one, kName);

   if (key == kRaises && one.get(kMax).is_null())
   {
      deny("raises only change a max formula of (", join(ResourceCompiler::formula_arguments(kMax), ", "), "): give ",
           name.value_or(""), " a max formula first");
   }

   std::vector<std::string> choices = role_choices(project, text_in(one, kScope), name);

   if (role.text() == nullptr || !contains(choices, *role.text()))
   {
      deny(key, ": a record role of the layout fitting a ", one.text_or(kScope, ""), " pool and no other resource's (",
           battles::listed(choices, "none: add one on the Record page"), ")");
   }

   if (key == kPersist && !generation::fillers(project, *role.text()).empty())
   {
      deny("the generation list sets ", json::repr(role), "; a persisted pool's role is filled by the engine (remove "
           "those entries on the Progression page first)");
   }
}

/// Checks what an empty resource does.
/// @return the resource that faints so far and stops doing so, or nothing
std::optional<std::string> check_empty(const BattleProject& project, const json::Object& one,
                                       const std::string& value)
{
   if (!contains(ResourceInfo::empty_rules(), value))
   {
      deny("empty: one of ", join(ResourceInfo::empty_rules(), ", "));
   }

   std::optional<std::string> pool = stats::pool_stat(project);

   if (value == kFaint && (!one.get(kScope).is(kBattler) || text_in(one, kStat) != pool))
   {
      deny("only a battler resource on the pool stat (", pool.value_or(""), ") faints its battler");
   }

   if (value != kFaint && one.get(kEmpty).is(kFaint))
   {
      deny(one.text_or(kName, ""), " is the faint resource: make another resource the faint one instead");
   }

   for (const json::Object* other : listed(project))
   {
      if (other->get(kEmpty).is(kFaint))
      {
         return value == kFaint && other != &one ? text_in(*other, kName) : std::nullopt;
      }
   }

   return std::nullopt;
}

void check_scope(const std::string& scope)
{
   if (!contains(ResourceInfo::scopes(), scope))
   {
      deny("a resource's scope is one of ", join(ResourceInfo::scopes(), ", "), " (got ", json::repr(scope), ")");
   }
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

std::vector<std::string> names(const BattleProject& project, const std::optional<std::string>& scope)
{
   std::vector<std::string> found;

   for (const json::Object* one : listed(project))
   {
      if (one->text(kName) != nullptr && (!scope || one->get(kScope).is(*scope)))
      {
         found.push_back(*one->text(kName));
      }
   }

   return found;
}

const json::Object& entry(const BattleProject& project, const std::string& name)
{
   const json::Object* found = named(project.data_of(kKey), kKey, name);

   if (found == nullptr)
   {
      deny("no resource ", json::repr(name), " (resources: ", or_none(names(project)), ")");
   }

   return *found;
}

std::vector<std::string> persist_roles(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const json::Object* one : listed(project))
   {
      if (one->text(kPersist) != nullptr)
      {
         found.push_back(*one->text(kPersist));
      }
   }

   return found;
}

std::vector<std::string> of_role(const BattleProject& project, const std::string& role)
{
   std::vector<std::string> found;

   for (const json::Object* one : listed(project))
   {
      for (const char* key : {kPersist, kRaises})
      {
         if (one->get(key).is(role))
         {
            found.push_back(message("resource ", battles::shown(one->get(kName)), " ", key));
         }
      }
   }

   return found;
}

void rename_role(const BattleProject& project, const std::string& old, const std::string& name)
{
   Follower follower(old, name);

   for (json::Object* one : edit_objects(project.live(kKey), kKey))
   {
      follower.follow(one, kPersist, "");
      follower.follow(one, kRaises, "");
   }
}

std::vector<ResourceRow> rows(const BattleProject& project)
{
   std::vector<json::Object> costs = mapped(moves(project), [&](const json::Object* move)
   {
      return cost_of(project, *move);
   });
   std::vector<ResourceRow> found;

   for (const json::Object* one : listed(project))
   {
      std::string name = one->text_or(kName, "");
      auto count = std::ranges::count_if(costs, [&](const json::Object& cost) { return cost.contains(name); });
      found.push_back({count_of(found), name, one->text_or(kLabel, name), text_in(*one, kScope), text_in(*one, kStat),
                       text_in(*one, kBase), text_in(*one, kMax), text_in(*one, kRaises), text_in(*one, kPersist),
                       one->text_or(kEmpty, kNoEmpty), one->get(kRegen), static_cast<int>(count)});
   }

   return found;
}

int most(const std::string& scope, const std::vector<std::string>& targets)
{
   return targets::least(targets::or_usual(targets), scope == kMove ? &battles::PlatformLimits::max_move_resources
                                                                     : &battles::PlatformLimits::max_battler_resources);
}

void compile(const BattleProject& project)
{
   const std::string where = "structure";
   std::string rules = project.ruleset().path().filename().string();
   Ruleset ruleset = GenerationScope::of(project).ruleset;
   battles::BattleTexts texts = project.texts();
   json::Value listed_stats = manifests::strip(project.data_of(stats::kKey).get(stats::kKey));
   std::vector<battles::StatInfo> all = battles::stat_compiler::compile_stats(
      listed_stats, ruleset, rules, battles::PlatformLimits::kUsual.max_stats, where, texts);
   CompiledLayout made = record::compile(project);

   if (!made.layout)
   {
      throw ManifestError(message("the record layout does not compile: ", *made.problem));
   }

   std::vector<std::string> targets = project.targets();
   battles::PlatformLimits limits = battles::PlatformLimits::kUsual;
   limits.max_move_resources = most(kMove, targets);
   limits.max_battler_resources = most(kBattler, targets);
   json::Value given = manifests::strip(project.data_of(kKey).get(kKey));
   json::Value turns = manifests::strip(project.data_of(turn::kKey).get(turn::kKey));
   ResourceCompiler(ruleset, rules).compile(given, all, *made.layout,
                                            battles::turn_compiler::compile_turn(turns, where), limits, where, texts);
}

std::vector<std::string> formula_choices(const BattleProject& project)
{
   constexpr size_t kArguments = 2;
   return kept(formulas::named(project), [&](const std::string& name)
   {
      std::optional<std::vector<std::string>> arguments = formulas::arguments_of(project, name);
      return arguments && arguments->size() == kArguments;
   });
}

std::vector<std::string> role_choices(const BattleProject& project, const std::optional<std::string>& scope,
                                      const std::optional<std::string>& current)
{
   int64_t count = scope == kMove ? record::move_slots(project) : 1;
   int64_t bits = scope == kMove ? kMovePoolBits : kBattlerPoolBits;
   std::vector<std::string> taken;

   for (const json::Object* one : listed(project))
   {
      if (text_in(*one, kName) != current)
      {
         taken.push_back(one->text_or(kPersist, ""));
         taken.push_back(one->text_or(kRaises, ""));
      }
   }

   taken.push_back(transformation::section(project).text_or(transformation::kFormRole, ""));
   auto fits = [&](const RoleRow& row)
   {
      const auto& engine = ResourceCompiler::engine_storage_roles();
      auto own = std::ranges::find(engine, row.name, &ResourceCompiler::StorageRole::role);
      bool is_allowed = row.is_custom || (own != engine.end() ? own->scope == scope : !scope);
      return !row.is_unknown && row.count == count && row.width && *row.width <= bits &&
             !contains(taken, row.name) && is_allowed;
   };
   return mapped(kept(record::rows(project), fits), &RoleRow::name);
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const NewResource& wanted)
{
   std::string name = check_name(project, wanted.name, std::nullopt);
   const std::string& scope = wanted.scope;
   check_scope(scope);
   std::vector<std::string> targets = project.targets();

   if (count_of(names(project, scope)) >= most(scope, targets))
   {
      deny("at most ", most(scope, targets), " ", scope, " resources on ", join(targets, ", "));
   }

   std::string label = wanted.label && is_filled(*wanted.label) ? trimmed(*wanted.label) : name;
   json::Object one = {{kName, name}, {kLabel, label}, {kScope, scope}};
   std::string base;

   if (scope == kBattler)
   {
      std::optional<std::string> stat = wanted.stat ? wanted.stat : free_stat(project);
      std::vector<std::string> all = stats::names(project);

      if (!stat || !contains(all, *stat))
      {
         deny("a battler resource's maximum is a stat (", join(all, ", "), "); got ", quoted(stat),
              " (add the stat on the Stats page first)");
      }

      one.set(kStat, *stat);
   }
   else
   {
      base = check_base(project, wanted.base_field.value_or(name), std::nullopt);
      one.set(kBase, base);
   }

   kept_compiling(project, [&]
   {
      insert_entry(project.live(kKey).array_or_new(kKey), one, wanted.at);

      if (scope == kMove)
      {
         set_bases(project, base, std::nullopt);
      }
   });
}

void remove(const BattleProject& project, const std::string& name)
{
   const json::Object& one = entry(project, name);

   if (one.get(kEmpty).is(kFaint))
   {
      deny(name, " is the faint resource (hit points): every battle needs it");
   }

   std::vector<std::string> users = payers(project, name);
   append(users, logic_references::users(project, kKey, name));

   if (!users.empty())
   {
      users.resize(std::min(users.size(), kShownUsers));
      deny("resource ", json::repr(name), " is still used by: ", join(users, ", "));
   }

   std::optional<std::string> before = ruleset_problem(project);
   std::optional<std::string> field = one.get(kScope).is(kMove) ? text_in(one, kBase) : std::nullopt;
   kept_compiling(project, [&]
   {
      if (field)
      {
         each_move(project, [&](json::Object& move) { move.remove(*field); });
      }

      json::Array& list = *project.live(kKey).edit_array(kKey);
      list.remove_at(static_cast<size_t>(place_of_named(list, name)));
   });
   check_ruleset_kept(project, "resource " + json::repr(name), before);
}

void move(const BattleProject& project, const std::string& name, int by)
{
   entry(project, name);
   const json::Array& list = *project.data_of(kKey).array(kKey);
   int from = place_of_named(list, name);
   int to = from + by;

   if (to >= 0 && to < static_cast<int>(list.size()))
   {
      kept_compiling(project, [&] { move_entry(*project.live(kKey).edit_array(kKey), from, by); });
   }
}

int rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   const json::Object& one = entry(project, old);
   std::string now = check_name(project, name, old);

   if (now == old)
   {
      return 0;
   }

   bool follows_base = one.get(kScope).is(kMove) && one.get(kBase).is(old);

   if (follows_base)
   {
      check_base(project, now, old);
   }

   int count = 0;
   kept_compiling(project, [&]
   {
      edit_entry(project, old).set(kName, now);
      each_move(project, [&](json::Object& move)
      {
         const json::Object* cost = move.child(kCosts);

         if (cost != nullptr && cost->contains(old))
         {
            rename_key(*move.edit_child(kCosts), old, now);
            count++;
         }
      });

      if (follows_base)
      {
         edit_entry(project, now).set(kBase, now);
         set_bases(project, now, old, false);
      }

      count += count_of(logic_references::per_owner(
         logic_references::follow(project, {kKey}, old, now, "Rename resource")));
   });

   if (follows_base)
   {
      count += static_cast<int>(std::ranges::count_if(moves(project), [&](const json::Object* move)
      {
         return move->contains(now);
      }));
   }

   return count;
}

void set_scope(const BattleProject& project, const std::string& name, const std::string& scope)
{
   const json::Object& one = entry(project, name);
   check_scope(scope);

   if (one.get(kScope).is(scope))
   {
      return;
   }

   if (one.get(kEmpty).is(kFaint))
   {
      deny(name, " is the faint resource: it is a battler resource");
   }

   if (count_of(names(project, scope)) >= most(scope))
   {
      deny("at most ", most(scope), " ", scope, " resources");
   }

   std::optional<std::string> stat = scope == kBattler ? free_stat(project) : std::nullopt;

   if (scope == kBattler && !stat)
   {
      deny("every stat is another resource's maximum (or the pool stat): add a stat first");
   }

   std::optional<std::string> field = scope == kMove ? std::optional(check_base(project, name, name)) : std::nullopt;
   std::optional<std::string> old_base = text_in(one, kBase);
   kept_compiling(project, [&]
   {
      json::Object& live = edit_entry(project, name);

      for (const char* key : {kStat, kBase, kMax, kRaises, kPersist})
      {
         live.remove(key);
      }

      live.set(kScope, scope);
      put(live, kStat, stat);
      put(live, kBase, field);
      put_in_order(live);

      if (field)
      {
         set_bases(project, *field, std::nullopt);
      }
      else if (old_base)
      {
         each_move(project, [&](json::Object& move) { move.remove(*old_base); });
      }
   });
}

void set(const BattleProject& project, const std::string& name, const std::string& key, json::Value value)
{
   const json::Object& one = entry(project, name);
   std::optional<std::string> scope = text_in(one, kScope);

   if (!value.is_null() && (key == kStat ? scope != kBattler : contains(kMoveOnly, key) && scope != kMove))
   {
      deny("only a ", key == kStat ? kBattler : kMove, " resource has a ", key);
   }

   std::function<void()> after = [] {};

   if (key == kLabel && !value.is_null())
   {
      if (value.text() == nullptr || !is_filled(*value.text()))
      {
         deny("label: a non-empty text");
      }

      std::string label = trimmed(*value.text());
      value = label == name ? json::Value() : json::Value(label);
   }
   else if (key == kStat)
   {
      check_stat(project, one, name, value);
   }
   else if (key == kBase)
   {
      if (value.text() == nullptr)
      {
         deny("a move resource always reads a base field");
      }

      std::string field = check_base(project, *value.text(), name);
      value = field;
      after = [&project, field, old = text_in(one, kBase)] { set_bases(project, field, old); };
   }
   else if (key == kMax && value.is_null())
   {
      if (!one.get(kRaises).is_null())
      {
         deny(name, "'s raises change its max formula: take the raises off first");
      }
   }
   else if (key == kMax)
   {
      check_formula(project, value, kMax);
   }
   else if ((key == kRaises || key == kPersist) && !value.is_null())
   {
      check_role(project, one, key, value);
   }
   else if (key == kEmpty)
   {
      std::string rule = value.text() != nullptr ? *value.text() : kNoEmpty;

      if (std::optional<std::string> former = check_empty(project, one, rule))
      {
         after = [&project, former] { edit_entry(project, *former).remove(kEmpty); };
      }

      value = rule == kNoEmpty ? json::Value() : value;
   }
   else if (key == kRegen && !value.is_null())
   {
      value = check_amount(project, value, kRegen, kLowestRegen, kHighestRegen);
      after = [&project] { turn::need_phase(project, kRegen); };
   }

   kept_compiling(project, [&]
   {
      json::Object& live = edit_entry(project, name);
      put(live, key, value);
      put_in_order(live);
      after();
   });
}

// -- What moves cost --------------------------------------------------------------------------------------------------

json::Object cost_of(const BattleProject& project, const json::Object& move)
{
   json::Object given = move.child(kCosts) != nullptr ? *move.child(kCosts) : default_cost(project);
   json::Object found;

   for (const std::string& name : names(project))
   {
      if (!is_nothing(given.get(name)))
      {
         found.set(name, given.get(name));
      }
   }

   return found;
}

std::optional<std::string> fallback_move(const BattleProject& project)
{
   const json::Object* rules = project.data_of(kRules).child(kRules);
   return rules != nullptr ? text_in(*rules, kFallback) : std::nullopt;
}

std::vector<CostRow> cost_rows(const BattleProject& project, const std::string& move)
{
   const json::Object* stated = battle_entries::entry(project, kMoves, move).child(kCosts);
   json::Object given = stated != nullptr ? *stated : default_cost(project);
   bool is_fallback = move == fallback_move(project);
   return mapped(listed(project), [&](const json::Object* one)
   {
      std::string name = one->text_or(kName, "");
      return CostRow{name, text_in(*one, kScope), is_fallback ? json::Value(0) : given.get(name, 0),
                     stated == nullptr, is_fallback};
   });
}

void set_cost(const BattleProject& project, const std::string& move, const std::string& resource, json::Value amount)
{
   const json::Object& given = battle_entries::entry(project, kMoves, move);
   const json::Object& one = entry(project, resource);
   bool of_moves = one.get(kScope).is(kMove);

   if (move == fallback_move(project))
   {
      deny(move, " is rules.fallback_move: it pays nothing, so it states no cost");
   }

   amount = amount.is_null() ? json::Value(of_moves ? ResourceCompiler::kDefaultCost : 0)
            : check_amount(project, amount, kCosts, 0, of_moves ? battles::kU8Max : battles::kU16Max);

   if (one.get(kEmpty).is(kFaint) && amount.integer() != nullptr)
   {
      std::optional<int64_t> top = highest(project, resource);

      if (top && *amount.integer() >= *top)
      {
         deny("a ", resource, " cost must stay below the most ", resource, " (", *top, "): paying never faints the "
              "user");
      }
   }

   json::Object cost = given.child(kCosts) != nullptr ? *given.child(kCosts) : default_cost(project);
   cost.set(resource, amount);
   kept_compiling(project, [&]
   {
      std::vector<std::string> known = names(project);
      json::Object written;

      for (const std::string& name : known)
      {
         if (!is_nothing(cost.get(name)))
         {
            written.set(name, cost.get(name));
         }
      }

      // What names no resource stays: the compiler reports it.
      for (const std::string& name : without(cost.keys(), known))
      {
         written.set(name, cost.get(name));
      }

      bool is_default = is_same(written, default_cost(project));
      put(battle_entries::edit_entry(project, kMoves, move), kCosts,
          is_default ? json::Value() : json::Value(std::move(written)));
   });
}

void reset_cost(const BattleProject& project, const std::string& move)
{
   battle_entries::entry(project, kMoves, move);
   battle_entries::edit_entry(project, kMoves, move).remove(kCosts);
}

std::vector<BaseRow> base_rows(const BattleProject& project, const std::string& move)
{
   const json::Object& given = battle_entries::entry(project, kMoves, move);
   std::vector<BaseRow> found;

   for (const json::Object* one : listed(project))
   {
      if (one->get(kScope).is(kMove) && one->text(kBase) != nullptr)
      {
         found.push_back({one->text_or(kName, ""), *one->text(kBase), given.get(*one->text(kBase))});
      }
   }

   return found;
}

int formula_count(const BattleProject& project)
{
   std::set<std::string> found;
   auto note_text = [&](const json::Value& value)
   {
      if (value.text() != nullptr)
      {
         found.insert(*value.text());
      }
   };

   for (const json::Object* one : listed(project))
   {
      note_text(one->get(kMax));
      note_text(one->get(kRegen));
   }

   for (const json::Object* move : moves(project))
   {
      if (const json::Object* cost = move->child(kCosts))
      {
         for (const std::string& key : cost->keys())
         {
            note_text(cost->get(key));
         }
      }
   }

   return count_of(found);
}

std::optional<int64_t> highest(const BattleProject& project, const std::string& name)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;

   if (!battle)
   {
      return std::nullopt;
   }

   auto made = std::ranges::find(battle->resources, name, &ResourceInfo::name);

   if (made == battle->resources.end())
   {
      return std::nullopt;
   }

   battles::ResourceChecks checks(battle->resources, battle->moves, battle->ruleset, battle->ruleset_name,
                                  battle->layout, battle->rules, battle->stats);
   return checks.cap(*made);
}

} // namespace resources
} // namespace jasper::battle_edits
