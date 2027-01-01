/// @file
/// See turn.h.
#include "battles/structure/turn.h"

#include <algorithm>
#include <map>

#include "battles/structure/guarded.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/turn_compiler.h"
#include "text.h"

namespace jasper::battle_edits::turn
{

namespace
{

namespace turns = battles::turn_compiler;

constexpr const char* kRun = "run";
constexpr const char* kSources = "sources";
constexpr const char* kEach = "each";
constexpr const char* kDelayed = "delayed";
constexpr const char* kWhere = "battle";

const std::map<std::string, std::string>& notes()
{
   static const std::map<std::string, std::string> kNotes = {
      {"weather", "the weather's residual and countdown"},
      {kBattlers, "each active battler's residual hooks, by source (its statuses, volatiles, ...)"},
      {"sides", "each side condition's residual and countdown"},
      {"field", "each field condition's residual and countdown"},
      {"regen", "the resources' end-of-turn amounts"},
      {kDelayed, "the pending effects of `delay` count down; one that is due lands (its move's land phase runs); "
                 "needed when the logic uses delay"},
   };
   return kNotes;
}

json::Object& live(const BattleProject& project)
{
   return project.live(kKey).child_or_new(kKey);
}

void guarded(const BattleProject& project, const std::function<void(json::Object&)>& change)
{
   keep_valid([&] { return problem_of(project); }, [&] { change(live(project)); });
}

json::Array& live_phases(const BattleProject& project)
{
   json::Object& turn = live(project);

   if (turn.array(kEnd) == nullptr)
   {
      json::Value usual = value_of(project).value.get(kEnd);
      live(project).set(kEnd, usual);
   }

   return *live(project).edit_array(kEnd);
}

/// A phase; throws DocumentError without it.
const json::Object& phase(const BattleProject& project, int index)
{
   const json::Array& list = live_phases(project);
   bool is_there = index >= 0 && index < static_cast<int>(list.size()) &&
                   list[static_cast<size_t>(index)].object() != nullptr;

   if (!is_there)
   {
      deny("no end-of-turn phase ", index, " (0-", static_cast<int>(list.size()) - 1, ")");
   }

   return *list[static_cast<size_t>(index)].object();
}

void set_phase(const BattleProject& project, int index, const std::string& key, const json::Value& value)
{
   guarded(project, [&](json::Object&) { put(*edit_object_at(live_phases(project), index), key, value); });
}

json::Value listed(const std::optional<std::vector<std::string>>& names)
{
   return names ? json::Value(json::Array::of(*names)) : json::Value();
}

} // namespace

const std::vector<std::pair<std::string, std::vector<std::string>>>& choices()
{
   static const std::vector<std::pair<std::string, std::vector<std::string>>> kChoices = {
      {kTie, turns::tie_rules()}, {kSendOut, turns::send_orders()}, {kSwitchIn, turns::switch_in_orders()},
   };
   return kChoices;
}

std::vector<std::string> bracket_names()
{
   return turns::default_turn().child(kBrackets)->keys();
}

std::string note_of(const std::string& run)
{
   auto found = notes().find(run);
   std::string note = found != notes().end() ? found->second : "an end-of-turn phase of the engine";
   return note + (contains(turns::once_phases(), run) ? " (exactly once)"
                  : run == kBattlers ? " (at least once)" : run == kDelayed ? " (at most once)" : "");
}

Value value_of(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object* stated = project.data_of(kKey).child(kKey);
   const json::Object& given = stated != nullptr ? *stated : kNothing;
   Value made = {turns::default_turn(), {}};

   for (const std::string& key : made.value.keys())
   {
      if (made.value.child(key) != nullptr && (!given.contains(key) || given.child(key) != nullptr))
      {
         const json::Object& own = given.child(key) != nullptr ? *given.child(key) : kNothing;
         json::Object& part = *made.value.edit_child(key);

         for (const std::string& name : part.keys())
         {
            if (own.contains(name))
            {
               part.set(name, own.get(name));
            }
            else
            {
               made.usual.insert(key + "." + name);
            }
         }
      }
      else if (given.contains(key))
      {
         made.value.set(key, given.get(key));
      }
      else
      {
         made.usual.insert(key);
      }
   }

   return made;
}

void compile(const BattleProject& project)
{
   turns::compile_turn(manifests::strip(project.data_of(kKey).get(kKey)), kWhere);
}

std::optional<std::string> problem_of(const BattleProject& project)
{
   return battle_edits::problem_of([&] { compile(project); });
}

void set_bracket(const BattleProject& project, const std::string& name, const json::Value& value)
{
   if (!contains(bracket_names(), name))
   {
      deny("no bracket ", json::repr(name), " (brackets: ", join(bracket_names(), ", "), ")");
   }

   bool is_move = name == kMoveBracket;
   const int64_t* number = value.integer();
   bool is_number = number != nullptr && *number >= turns::kMinBracket && *number <= turns::kMaxBracket;

   if (!value.is_null() && !is_number && !(is_move && value.is(turns::kMovePriority)))
   {
      std::string more = is_move ? message(" or '", turns::kMovePriority, "'") : "";
      deny("bracket ", name, ": ", turns::kMinBracket, " to ", turns::kMaxBracket, more, ", got ",
           json::repr(value));
   }

   guarded(project, [&](json::Object& turn) { put(turn.child_or_new(kBrackets), name, value); });
}

void set_choice(const BattleProject& project, const std::string& key, const std::optional<std::string>& value)
{
   auto found = std::ranges::find(choices(), key, [](const auto& one) { return one.first; });

   if (found == choices().end())
   {
      deny("no turn setting ", json::repr(key), " (",
           names_joined(choices(), [](const auto& one) { return one.first; }), ")");
   }

   if (value && !contains(found->second, *value))
   {
      deny(key, ": one of ", join(found->second, ", "), ", got ", json::repr(*value));
   }

   guarded(project, [&](json::Object& turn)
   {
      put(key == kTie ? turn : turn.child_or_new(kSwitching), split(key, '.').back(), value);
   });
}

std::vector<std::string> effect_order(const BattleProject& project)
{
   return value_of(project).value.texts(kOrder);
}

void set_effect_order(const BattleProject& project, const std::optional<std::vector<std::string>>& order)
{
   if (order)
   {
      std::vector<std::string> given = *order;
      std::vector<std::string> wanted = turns::sources();
      std::ranges::sort(given);
      std::ranges::sort(wanted);

      if (given != wanted)
      {
         deny("effect_order lists every source once (", join(turns::sources(), ", "), ")");
      }
   }

   guarded(project, [&](json::Object& turn) { put(turn, kOrder, listed(order)); });
}

void move_source(const BattleProject& project, const std::string& name, int by)
{
   std::vector<std::string> order = effect_order(project);
   auto from = std::ranges::find(order, name);

   if (from == order.end())
   {
      deny("no source ", json::repr(name), " (", join(order, ", "), ")");
   }

   auto to = (from - order.begin()) + by;

   if (to >= 0 && to < count_of(order))
   {
      order.erase(from);
      order.insert(order.begin() + to, name);
      set_effect_order(project, order);
   }
}

std::vector<PhaseRow> phases(const BattleProject& project)
{
   static const json::Object kNothing;
   Value all = value_of(project);
   const json::Array* list = all.value.array(kEnd);
   std::vector<PhaseRow> found;

   for (size_t i = 0; list != nullptr && i < list->size(); i++)
   {
      const json::Object* given = (*list)[i].object();
      const json::Object& one = given != nullptr ? *given : kNothing;
      PhaseRow row = {.index = static_cast<int>(i), .run = {}, .sources = {}, .runs = {}, .each = {},
                      .is_default = all.usual.contains(kEnd)};

      if (one.text(kRun) != nullptr)
      {
         row.run = *one.text(kRun);
      }

      if (one.array(kSources) != nullptr)
      {
         row.sources = one.texts(kSources);
      }

      if (row.run == kBattlers)
      {
         row.runs = row.sources ? *row.sources : all.value.texts(kOrder);
      }

      if (row.run && contains(turns::each_phases(), *row.run))
      {
         row.each = one.text_or(kEach, turns::phase_each()[0]);
      }

      found.push_back(std::move(row));
   }

   return found;
}

void add_phase(const BattleProject& project, const std::string& run, std::optional<int> at)
{
   if (!contains(turns::end_phases(), run))
   {
      deny("no phase ", json::repr(run), " (", join(turns::end_phases(), ", "), ")");
   }

   if (count_of(phases(project)) >= turns::kMaxEndPhases)
   {
      deny("at most ", turns::kMaxEndPhases, " end-of-turn phases (the engine's limit)");
   }

   guarded(project, [&](json::Object&) { insert_entry(live_phases(project), json::Object{{kRun, run}}, at); });
}

void need_phase(const BattleProject& project, const std::string& run)
{
   if (std::ranges::none_of(phases(project), [&](const PhaseRow& row) { return row.run == run; }))
   {
      add_phase(project, run);
   }
}

void remove_phase(const BattleProject& project, int index)
{
   phase(project, index);
   guarded(project, [&](json::Object&) { live_phases(project).remove_at(static_cast<size_t>(index)); });
}

void move_phase_to(const BattleProject& project, int index, int to)
{
   phase(project, index);

   if (to >= 0 && to < static_cast<int>(live_phases(project).size()) && to != index)
   {
      guarded(project, [&](json::Object&) { place_entry(live_phases(project), index, to); });
   }
}

void set_phase_sources(const BattleProject& project, int index, const std::optional<std::vector<std::string>>& names)
{
   if (!phase(project, index).get(kRun).is(kBattlers))
   {
      deny("only a ", kBattlers, " phase lists sources");
   }

   if (names && (names->empty() || distinct(*names).size() != names->size() ||
                 !without(*names, turns::sources()).empty()))
   {
      deny("sources: a non-empty list of distinct sources (", join(turns::sources(), ", "), ")");
   }

   set_phase(project, index, kSources, listed(names));
}

void set_phase_each(const BattleProject& project, int index, const std::optional<std::string>& each)
{
   const std::string* run = phase(project, index).text(kRun);

   if (run == nullptr || !contains(turns::each_phases(), *run))
   {
      deny("only a ", join(turns::each_phases(), " or "), " phase says for whom its residual runs");
   }

   if (each && !contains(turns::phase_each(), *each))
   {
      deny("each: one of ", join(turns::phase_each(), ", "), ", got ", json::repr(*each));
   }

   set_phase(project, index, kEach, each ? json::Value(*each) : json::Value());
}

void reset(const BattleProject& project, const std::string& key)
{
   if (key == kKey)
   {
      project.live(kKey).remove(kKey);
      return;
   }

   if (!turns::default_turn().contains(key))
   {
      deny("no turn part ", json::repr(key), " (", join(turns::default_turn().keys(), ", "), ")");
   }

   const json::Object* given = project.data_of(kKey).child(kKey);

   if (given != nullptr && given->contains(key))
   {
      guarded(project, [&](json::Object& turn) { turn.remove(key); });
   }
}

} // namespace jasper::battle_edits::turn
