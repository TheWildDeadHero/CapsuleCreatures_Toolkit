/// @file
/// See edit_parts.h.
#include "bestiaries/edit_parts.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::bestiary_edits::parts
{

namespace
{

namespace words = bestiaries;
using battle_edits::deny;
using battle_edits::edit_objects;

constexpr const char* kResearchKey = "research";

/// The functions of a kind, for changing them.
std::vector<json::Object*> functions_of(json::Object& data, const std::string& kind)
{
   std::vector<json::Object*> found = edit_objects(data, words::kFunctions);
   std::erase_if(found, [&](const json::Object* one) { return !one->get(words::kKind).is(kind); });
   return found;
}

} // namespace

std::string clean(const std::string& name, const std::string& what)
{
   std::string own = trimmed(name);

   if (own.empty())
   {
      deny("a ", what, " needs a name");
   }

   return own;
}

void refuse_taken(const std::vector<std::string>& names, const std::string& name, const std::string& what)
{
   if (contains(names, name))
   {
      deny("there is ", what, " ", json::repr(name), " already");
   }
}

int insert(json::Array& list, json::Object part, const Place& place)
{
   return battle_edits::insert_entry(list, std::move(part), place);
}

json::Object& part(json::Object& data, const std::string& list, const std::string& name, const std::string& key)
{
   std::vector<json::Object*> all = edit_objects(data, list);
   auto found = std::ranges::find_if(all, [&](const json::Object* one) { return one->get(key).is(name); });

   if (found == all.end())
   {
      deny("no ", json::repr(name), " in ", list);
   }

   return **found;
}

void remove(json::Object& data, const std::string& list, const std::string& name, const std::string& key)
{
   if (json::Array* all = data.edit_array(list))
   {
      std::erase_if(all->edit_all(), [&](const json::Value& one)
      {
         return one.object() != nullptr && one.object()->get(key).is(name);
      });
   }
}

int swap(Bestiary& bestiary, const std::string& label, const std::string& list, int from, int by)
{
   const json::Array* all = bestiary.data().array(list);
   int to = from + by;

   if (all == nullptr || to < 0 || to >= count_of(*all))
   {
      return from;
   }

   bestiary.change(label, [&](json::Object& data) { battle_edits::move_entry(*data.edit_array(list), from, by); });
   return to;
}

json::Object& function(json::Object& data, const std::string& kind)
{
   std::vector<json::Object*> found = functions_of(data, kind);

   if (found.empty())
   {
      deny("the bestiary declares no ", kind, " function");
   }

   return *found.front();
}

int shift(Bestiary& bestiary, const std::string& label, const std::string& kind, const std::string& list, int from,
          int by)
{
   const json::Object* owner = bestiary.function(kind);
   const json::Array* all = owner != nullptr ? owner->array(list) : nullptr;
   int to = all != nullptr ? std::clamp(from + by, 0, count_of(*all) - 1) : from;

   if (to != from)
   {
      bestiary.change(label, [&](json::Object& data)
      {
         battle_edits::place_entry(*function(data, kind).edit_array(list), from, to);
      });
   }

   return to;
}

bool rename_text(json::Array& list, const std::string& old, const std::string& name)
{
   if (!list.contains(old))
   {
      return false;
   }

   for (json::Value& one : list.edit_all())
   {
      one = one.is(old) ? json::Value(name) : one;
   }

   return true;
}

bool remove_text(json::Array& list, const std::string& name)
{
   return list.contains(name) &&
          std::erase_if(list.edit_all(), [&](const json::Value& one) { return one.is(name); }) > 0;
}

// -- values -----------------------------------------------------------------------------------------------------------

json::Object& values(json::Object& data)
{
   return data.child_or_new(words::kValues);
}

std::vector<json::Object*> all_values(json::Object& data)
{
   std::vector<json::Object*> found;
   json::Object& all = values(data);

   for (const std::string& key : all.keys())
   {
      if (json::Object* own = all.edit_child(key))
      {
         found.push_back(own);
      }
   }

   return found;
}

void tidy(json::Object& data, const std::string& key)
{
   const json::Object* own = values(data).child(key);

   if (own != nullptr && own->empty())
   {
      values(data).remove(key);
   }
}

int drop_values(json::Object& data, const std::string& name)
{
   int count = 0;

   for (json::Object* own : all_values(data))
   {
      count += own->remove(name) ? 1 : 0;
   }

   for (const std::string& key : values(data).keys())
   {
      tidy(data, key);
   }

   return count;
}

int rename_values(json::Object& data, const std::string& old, const std::string& name)
{
   int count = 0;

   for (json::Object* own : all_values(data))
   {
      if (own->contains(old))
      {
         battle_edits::rename_key(*own, old, name);
         count++;
      }
   }

   return count;
}

void tidy_override(json::Object& data, const std::string& key, const std::string& habitat)
{
   json::Object* own = values(data).edit_child(key);
   json::Object* changes = own != nullptr ? own->edit_child(habitat) : nullptr;

   if (changes == nullptr)
   {
      return;
   }

   for (const char* list : {words::kAdd, words::kRemove})
   {
      if (!changes->get(list).is_truthy())
      {
         changes->remove(list);
      }
   }

   if (const bool* is_hidden = changes->get(words::kHidden).flag(); is_hidden != nullptr && !*is_hidden)
   {
      changes->remove(words::kHidden);
   }

   if (changes->empty())
   {
      own->remove(habitat);
   }

   tidy(data, key);
}

// -- subjects ---------------------------------------------------------------------------------------------------------

std::vector<json::Object*> tasks(json::Object& data)
{
   std::vector<json::Object*> found;

   for (json::Object* research : functions_of(data, words::kResearch))
   {
      append(found, edit_objects(*research, words::kTasks));
   }

   return found;
}

void rename_subject(json::Object& data, const std::string& old, const std::string& name)
{
   for (json::Object* reveal : functions_of(data, words::kReveal))
   {
      for (json::Object* rule : edit_objects(*reveal, words::kRules))
      {
         if (json::Array* shown = rule->edit_array(words::kParams))
         {
            rename_text(*shown, old, name);
         }

         std::vector<json::Object*> conditions = edit_objects(*rule, words::kWhen);

         if (json::Object* only = rule->edit_child(words::kWhen))
         {
            conditions = {only};
         }

         for (json::Object* condition : conditions)
         {
            if (condition->get(words::kParam).is(old))
            {
               condition->set(words::kParam, name);
            }

            if (condition->contains(words::kResearchLevel) && condition->get(kResearchKey).is(old))
            {
               condition->set(kResearchKey, name);
            }
         }
      }
   }

   for (json::Object* task : tasks(data))
   {
      if (task->get(words::kCounter).is(old))
      {
         task->set(words::kCounter, name);
      }
   }
}

void drop_subject(json::Object& data, const std::string& name)
{
   for (json::Object* reveal : functions_of(data, words::kReveal))
   {
      json::Array* rules = reveal->edit_array(words::kRules);

      if (rules == nullptr)
      {
         continue;
      }

      std::erase_if(rules->edit_all(), [&](json::Value& one)
      {
         json::Object* rule = one.edit_object();
         json::Array* shown = rule != nullptr ? rule->edit_array(words::kParams) : nullptr;
         return shown != nullptr && remove_text(*shown, name) && shown->empty();
      });
   }
}

} // namespace jasper::bestiary_edits::parts
