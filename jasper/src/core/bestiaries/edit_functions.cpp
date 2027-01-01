/// @file
/// Changes of a bestiary's functions: the habitat, its tiers, the reveal rules and the research; see
/// bestiary_edits.h.
#include <algorithm>

#include "battles/entry_tools.h"
#include "bestiaries/bestiary_edits.h"
#include "bestiaries/edit_parts.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::bestiary_edits
{

namespace
{

using namespace parts;
namespace words = bestiaries;
using battle_edits::deny;
using words::kFunctions;
using words::kHabitat;
using words::kName;
using words::kResearch;
using words::kReveal;
using words::kTiers;

void need_function(const Bestiary& bestiary, const std::string& name)
{
   if (!contains(names_in(bestiary.functions()), name))
   {
      deny("no function ", json::repr(name));
   }
}

std::string habitat_name(const Bestiary& bestiary)
{
   const json::Object* habitat = bestiary.function(kHabitat);
   const std::string* name = habitat != nullptr ? habitat->text(kName) : nullptr;

   if (name == nullptr)
   {
      deny("the bestiary declares no habitat function (`bestiary PROJECT function add habitat`)");
   }

   return *name;
}

int tier_place(const Bestiary& bestiary, const std::string& name)
{
   habitat_name(bestiary);
   std::vector<std::string> names = names_in(bestiary.tiers());
   int place = index_of(names, name);

   if (place < 0)
   {
      deny("no tier ", json::repr(name), " (tiers: ", words::listed(names, "none"), ")");
   }

   return place;
}

void need_reveal(const Bestiary& bestiary)
{
   if (bestiary.function(kReveal) == nullptr)
   {
      deny("the bestiary declares no reveal function (`bestiary PROJECT function add reveal --kind reveal`)");
   }
}

void check_rule(const Bestiary& bestiary, int rule)
{
   need_reveal(bestiary);
   int count = count_of(bestiary.reveal_rules());

   if (rule < 0 || rule >= count)
   {
      deny("no reveal rule ", rule + 1, " (the reveal has ", count, ")");
   }
}

json::Array checked_subjects(const Bestiary& bestiary, const std::vector<std::string>& shown)
{
   std::vector<std::string> known = bestiary.subjects();

   for (const std::string& name : shown)
   {
      if (!contains(known, name))
      {
         deny("no parameter or function ", json::repr(name), " (a rule shows: ", words::listed(known, "none"), ")");
      }
   }

   if (shown.empty())
   {
      deny("a rule shows at least one parameter or function");
   }

   return json::Array::of(shown);
}

void need_research(const Bestiary& bestiary)
{
   if (bestiary.function(kResearch) == nullptr)
   {
      deny("the bestiary declares no research function (`bestiary PROJECT function add research --kind research`)");
   }
}

void apply(json::Object& task, const TaskSettings& settings)
{
   auto text = [](const OptionalText& given) { return given ? json::Value(*given) : json::Value(); };
   const std::vector<std::pair<std::string, json::Value>> given = {
      {words::kEvent, text(settings.event)},
      {words::kCounter, text(settings.counter)},
      {words::kSteps, settings.steps ? json::Value(*settings.steps) : json::Value()},
      {words::kPoints, settings.points},
      {words::kMove, text(settings.move)},
      {words::kEntries, settings.entries ? json::Value(json::Array::of(*settings.entries)) : json::Value()},
   };

   for (const auto& [key, value] : given)
   {
      bool can_go = key == words::kMove || key == words::kEntries;

      if (can_go && !value.is_null() && !value.is_truthy())
      {
         task.remove(key);
      }
      else if (!value.is_null())
      {
         task.set(key, value);
      }
   }
}

} // namespace

// -- functions --------------------------------------------------------------------------------------------------------

void add_function(Bestiary& bestiary, const std::string& function, const std::string& kind)
{
   std::string name = clean(function, "function");
   json::Object made = {{kName, name}, {words::kKind, kind}};

   if (kind == kReveal)
   {
      made.set(words::kRules, json::Array());
   }
   else if (kind == kResearch)
   {
      made.set(words::kTasks, json::Array());
      made.set(words::kLevels, json::Array());
   }

   bestiary.change(message("Add function ", name), [&](json::Object& data)
   {
      data.array_or_new(kFunctions).add(made);
   });
}

int remove_function(Bestiary& bestiary, const std::string& name)
{
   need_function(bestiary, name);
   int count = 0;
   bestiary.change(message("Remove function ", name), [&](json::Object& data)
   {
      remove(data, kFunctions, name);
      drop_subject(data, name);
      count = drop_values(data, name);
   });
   return count;
}

int rename_function(Bestiary& bestiary, const std::string& old, const std::string& new_name)
{
   std::string name = clean(new_name, "function");
   need_function(bestiary, old);
   int count = 0;
   bestiary.change(message("Rename function ", old), [&](json::Object& data)
   {
      part(data, kFunctions, old).set(kName, name);
      rename_subject(data, old, name);
      count = rename_values(data, old, name);
   });
   return count;
}

// -- the habitat ------------------------------------------------------------------------------------------------------

HabitatChanges habitat_changes(const Bestiary& bestiary, const std::string& key)
{
   json::Value own = bestiary.value(key, habitat_name(bestiary));

   if (own.object() == nullptr)
   {
      return {{}, {}, false};
   }

   return {own.object()->texts(words::kAdd), own.object()->texts(words::kRemove),
           own.object()->get(words::kHidden).is_truthy()};
}

void change_habitat(Bestiary& bestiary, const std::string& key, const std::vector<std::string>& add,
                    const std::vector<std::string>& remove, const std::vector<std::string>& clear,
                    const std::optional<bool>& hidden)
{
   std::string habitat = habitat_name(bestiary);
   bestiary.entry(key);
   HabitatChanges changes = habitat_changes(bestiary, key);

   for (const std::vector<std::string>* areas : {&add, &remove, &clear})
   {
      for (const std::string& area : *areas)
      {
         bestiary.area(area);
      }
   }

   auto put_in = [](std::vector<std::string>& wanted, std::vector<std::string>& other, const std::string& area)
   {
      std::erase(other, area);

      if (!contains(wanted, area))
      {
         wanted.push_back(area);
      }
   };

   for (const std::string& area : add)
   {
      put_in(changes.added, changes.removed, area);
   }

   for (const std::string& area : remove)
   {
      put_in(changes.removed, changes.added, area);
   }

   json::Object made = {
      {words::kAdd, json::Array::of(without(changes.added, clear))},
      {words::kRemove, json::Array::of(without(changes.removed, clear))},
      {words::kHidden, hidden.value_or(changes.is_hidden)},
   };
   bestiary.change(message(key, " habitat"), [&](json::Object& data)
   {
      values(data).child_or_new(key).set(habitat, made);
      tidy_override(data, key, habitat);
   });
}

void add_tier(Bestiary& bestiary, const std::string& tier, const json::Value& least, const Place& place)
{
   habitat_name(bestiary);
   std::string name = clean(tier, "tier");
   refuse_taken(names_in(bestiary.tiers()), name, "a tier");
   bestiary.change(message("Add tier ", name), [&](json::Object& data)
   {
      insert(function(data, kHabitat).array_or_new(kTiers), json::Object{{kName, name}, {words::kMin, least}}, place);
   });
}

void remove_tier(Bestiary& bestiary, const std::string& name)
{
   int place = tier_place(bestiary, name);
   bestiary.change(message("Remove tier ", name), [&](json::Object& data)
   {
      json::Object& habitat = function(data, kHabitat);
      json::Array& tiers = habitat.array_or_new(kTiers);
      tiers.remove_at(static_cast<size_t>(place));

      if (tiers.empty())
      {
         habitat.remove(kTiers);
      }
   });
}

void set_tier(Bestiary& bestiary, const std::string& name, const OptionalText& new_name, const json::Value& least)
{
   int place = tier_place(bestiary, name);
   std::string wanted = new_name ? clean(*new_name, "tier") : name;

   if (wanted != name)
   {
      refuse_taken(names_in(bestiary.tiers()), wanted, "a tier");
   }

   bestiary.change(message("Tier ", name), [&](json::Object& data)
   {
      json::Object& tier =
         *battle_edits::edit_objects(function(data, kHabitat), kTiers)[static_cast<size_t>(place)];
      tier.set(kName, wanted);
      tier.set(words::kMin, least.is_null() ? tier.get(words::kMin) : least);
   });
}

int move_tier(Bestiary& bestiary, const std::string& name, int by)
{
   return shift(bestiary, message("Move tier ", name), kHabitat, kTiers, tier_place(bestiary, name), by);
}

int clear_tiers(Bestiary& bestiary)
{
   habitat_name(bestiary);
   int count = count_of(bestiary.tiers());

   if (count > 0)
   {
      bestiary.change("Clear tiers", [](json::Object& data) { function(data, kHabitat).remove(kTiers); });
   }

   return count;
}

// -- the reveal -------------------------------------------------------------------------------------------------------

int add_rule(Bestiary& bestiary, const std::vector<std::string>& shown, const json::Value& when, const Place& place)
{
   need_reveal(bestiary);
   json::Object rule = {{words::kParams, checked_subjects(bestiary, shown)}, {words::kWhen, when}};
   int at = 0;
   bestiary.change("Add reveal rule", [&](json::Object& data)
   {
      at = insert(function(data, kReveal).array_or_new(words::kRules), rule, place);
   });
   return at;
}

void remove_rule(Bestiary& bestiary, int rule)
{
   check_rule(bestiary, rule);
   bestiary.change("Remove reveal rule", [&](json::Object& data)
   {
      function(data, kReveal).array_or_new(words::kRules).remove_at(static_cast<size_t>(rule));
   });
}

void set_rule(Bestiary& bestiary, int rule, const OptionalTexts& shown, const json::Value& when)
{
   check_rule(bestiary, rule);
   std::optional<json::Array> subjects = shown ? std::optional(checked_subjects(bestiary, *shown)) : std::nullopt;
   bestiary.change("Reveal rule", [&](json::Object& data)
   {
      json::Object& changed =
         *battle_edits::edit_objects(function(data, kReveal), words::kRules)[static_cast<size_t>(rule)];

      if (subjects)
      {
         changed.set(words::kParams, *subjects);
      }

      if (!when.is_null())
      {
         changed.set(words::kWhen, when);
      }
   });
}

int move_rule(Bestiary& bestiary, int rule, int by)
{
   check_rule(bestiary, rule);
   return shift(bestiary, "Move reveal rule", kReveal, words::kRules, rule, by);
}

// -- research ---------------------------------------------------------------------------------------------------------

int add_task(Bestiary& bestiary, const std::string& task, const TaskSettings& settings, const Place& place)
{
   need_research(bestiary);
   std::string name = clean(task, "task");
   refuse_taken(names_in(bestiary.research_tasks()), name, "a research task");
   json::Object made = {{kName, name}};
   apply(made, settings);
   int at = 0;
   bestiary.change(message("Add research task ", name), [&](json::Object& data)
   {
      at = insert(function(data, kResearch).array_or_new(words::kTasks), made, place);
   });
   return at;
}

void remove_task(Bestiary& bestiary, const std::string& name)
{
   need_research(bestiary);
   bestiary.task(name);
   bestiary.change(message("Remove research task ", name), [&](json::Object& data)
   {
      remove(function(data, kResearch), words::kTasks, name);
   });
}

void set_task(Bestiary& bestiary, const std::string& name, const OptionalText& new_name, const TaskSettings& settings)
{
   bestiary.task(name);
   std::string wanted = new_name ? clean(*new_name, "task") : name;

   if (wanted != name)
   {
      refuse_taken(names_in(bestiary.research_tasks()), wanted, "a research task");
   }

   bestiary.change(message("Research task ", name), [&](json::Object& data)
   {
      json::Object& task = part(function(data, kResearch), words::kTasks, name);
      task.set(kName, wanted);
      apply(task, settings);
   });
}

int move_task(Bestiary& bestiary, const std::string& name, int by)
{
   need_research(bestiary);
   bestiary.task(name);
   return shift(bestiary, message("Move research task ", name), kResearch, words::kTasks,
                index_of(names_in(bestiary.research_tasks()), name), by);
}

void set_levels(Bestiary& bestiary, const json::Array& levels)
{
   need_research(bestiary);
   bestiary.change("Research levels",
                   [&](json::Object& data) { function(data, kResearch).set(words::kLevels, levels); });
}

} // namespace jasper::bestiary_edits
