/// @file
/// See interaction_edits.h.
#include "world_edits/interaction_edits.h"

#include <algorithm>
#include <array>
#include <string_view>

#include "compilers/world_bindings.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/behavior_edits.h"
#include "world_edits/mode_edits.h"

namespace jasper::interaction_edits
{

namespace
{

constexpr const char* kKey = "interactions";

/// Every key, in the order a rule is written in.
constexpr std::array kKeys = {kBehavior, kScript, kFacing, kVehicle, kFlag, kSameLevel, kAfterActions};

/// The conditions that name something.
constexpr std::array kNamed = {kFacing, kVehicle, kFlag};

bool is_switch(std::string_view key)
{
   return key == kSameLevel || key == kAfterActions;
}

void check(const json::Object& world, const json::Array& rules, const WorldNames& names)
{
   json::Object given = {{kKey, rules}};
   Interaction::read(given, behavior_edits::names(world), mode_edits::names(world), names);
}

/// A rule without what means "any", in the keys' order.
json::Object clean(const json::Object& rule)
{
   json::Object made;

   for (const char* key : kKeys)
   {
      const json::Value& value = rule.get(key);
      bool is_left_out = is_switch(key) ? !value.is_truthy() && value.text() == nullptr : value.is("");

      if (!value.is_null() && !is_left_out)
      {
         made.set(key, value);
      }
   }

   return made;
}

/// Keeps rules the engine takes. Scripts and flags may be written later, so any name counts here.
void store(json::Object& world, const json::Array& rules)
{
   WorldNames names;
   names.takes_any = true;
   check(world, rules, names);

   if (rules.empty())
   {
      world.remove(kKey);
   }
   else
   {
      world.set(kKey, rules);
   }
}

const json::Object& rule_at(const json::Array& rules, int index)
{
   bool is_there = index >= 0 && static_cast<size_t>(index) < rules.size();
   const json::Object* rule = is_there ? rules[static_cast<size_t>(index)].object() : nullptr;

   if (rule == nullptr)
   {
      throw DocumentError(message("no interaction rule ", index));
   }

   return *rule;
}

/// Whether an earlier rule holds whenever a later one does.
bool covers(const json::Object& earlier, const json::Object& later)
{
   return earlier.get(kBehavior) == later.get(kBehavior) &&
          earlier.get(kAfterActions).is_truthy() == later.get(kAfterActions).is_truthy() &&
          std::ranges::all_of(kNamed, [&](const char* key)
          {
             return earlier.get(key).is_null() || earlier.get(key) == later.get(key);
          }) &&
          (!earlier.get(kSameLevel).is_truthy() || later.get(kSameLevel).is_truthy());
}

/// The rules an earlier one always comes before.
std::vector<std::string> covered_rules(const std::vector<const json::Object*>& rules)
{
   std::vector<std::string> found;

   for (size_t i = 0; i < rules.size(); i++)
   {
      for (size_t earlier = 0; earlier < i; earlier++)
      {
         if (covers(*rules[earlier], *rules[i]))
         {
            found.push_back(message("warning: rule ", i, " (", json::words(rules[i]->get(kBehavior)), " -> ",
                                    json::words(rules[i]->get(kScript)), ") never runs: rule ", earlier,
                                    " is tried first and holds whenever it does"));
            break;
         }
      }
   }

   return found;
}

} // namespace

json::Array rules(const json::Object& world)
{
   const json::Array* rules = world.array(kKey);
   return rules != nullptr ? *rules : json::Array();
}

void add(json::Object& world, const json::Object& rule, std::optional<int> place)
{
   json::Array list = rules(world);
   int last = static_cast<int>(list.size());
   std::vector<json::Value>& all = list.edit_all();
   all.insert(all.begin() + std::clamp(place.value_or(last), 0, last), clean(rule));
   store(world, list);
}

void set(json::Object& world, int index, const json::Object& fields)
{
   json::Array list = rules(world);
   json::Object changed = rule_at(list, index);
   std::vector<std::string> unknown = fields.keys();
   std::vector<std::string> known(kKeys.begin(), kKeys.end());
   std::erase_if(unknown, [&](const std::string& key) { return contains(known, key); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      throw DocumentError(message("a rule has no ", join(unknown, ", "), " (its keys: ", join(known, ", "), ")"));
   }

   for (const auto& [key, value] : fields)
   {
      changed.set(key, value);
   }

   list.edit(static_cast<size_t>(index)) = clean(changed);
   store(world, list);
}

void remove(json::Object& world, int index)
{
   json::Array list = rules(world);
   rule_at(list, index);
   list.remove_at(static_cast<size_t>(index));
   store(world, list);
}

int move(json::Object& world, int index, int delta)
{
   json::Array list = rules(world);
   json::Value rule = rule_at(list, index);
   int place = std::clamp(index + delta, 0, static_cast<int>(list.size()) - 1);
   list.remove_at(static_cast<size_t>(index));

   std::vector<json::Value>& all = list.edit_all();
   all.insert(all.begin() + place, std::move(rule));
   store(world, list);
   return place;
}

std::vector<std::string> problems(const json::Object& world, const WorldScripts::Names& scripts)
{
   json::Array list = rules(world);
   std::vector<std::string> found;

   if (list.empty())
   {
      return found;
   }

   // Without a manifest the compiler asks for one; one with errors can't be checked against.
   bool is_unread = scripts.problem && scripts.file;
   WorldNames names = scripts.checked();
   names.takes_any = is_unread;

   if (is_unread)
   {
      found.push_back("warning: scripts and flags not checked: " + *scripts.problem);
   }

   try
   {
      check(world, list, names);
   }
   catch (const StudioError& e)
   {
      found.push_back(message("error: ", e.what()));
      return found;
   }

   std::vector<std::string> covered = covered_rules(list.objects());
   found.insert(found.end(), covered.begin(), covered.end());
   return found;
}

} // namespace jasper::interaction_edits
