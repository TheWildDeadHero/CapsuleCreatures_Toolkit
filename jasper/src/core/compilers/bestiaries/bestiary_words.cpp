/// @file
/// See bestiary_words.h.
#include "compilers/bestiaries/bestiary_words.h"

#include <algorithm>
#include <map>

#include "json/json_text.h"

namespace jasper::bestiaries
{

const std::set<std::string>& keys_of(const std::string& part)
{
   static const std::map<std::string, std::set<std::string>> kKeys = {
      {"file", {"schema", "id", "entries", "dexes", "parameters", "areas", "functions", "values"}},
      {"entry", {"key", "species"}},
      {"dex", {"name", "entries", "scope"}},
      {"place", {"name", "maps"}},
      {"held_items", {"name", "kind"}},
      {"habitat", {"name", "kind", "tiers"}},
      {"tier", {"name", "min"}},
      {"reveal", {"name", "kind", "rules"}},
      {"reveal_rule", {"params", "when"}},
      {"at_least", {"param", "at_least"}},
      {"research_level", {"research_level", "research"}},
      {"research", {"name", "kind", "tasks", "levels"}},
      {"task", {"name", "event", "move", "counter", "steps", "points", "entries"}},
      {"override", {"add", "remove", "hidden"}},
      {"number", {"name", "kind", "storage", "default", "bits", "min", "max"}},
      {"text", {"name", "kind", "storage", "default", "max"}},
      {"choice", {"name", "kind", "storage", "default", "choices"}},
      {"flags", {"name", "kind", "storage", "default", "flags"}},
      {"species", {"name", "kind", "storage", "default"}},
      {"area", {"name", "kind", "storage", "default"}},
      {"list", {"name", "kind", "storage", "default", "of", "length", "bits", "min", "max", "choices", "flags"}},
   };
   return kKeys.at(part);
}

const std::vector<std::string>& item_kinds()
{
   static const std::vector<std::string> kKinds = {kNumber, kText, kChoice, kFlags, kSpecies, kArea};
   return kKinds;
}

const std::vector<std::string>& storages()
{
   static const std::vector<std::string> kStorages = {kRom, kSave};
   return kStorages;
}

const std::vector<std::string>& function_kinds()
{
   static const std::vector<std::string> kKinds = {kHabitat, kReveal, kHeldItems, kResearch};
   return kKinds;
}

const std::vector<std::string>& task_events()
{
   static const std::vector<std::string> kEvents = {"recruited",    "defeated", "transformed",
                                                    "form_changed", kMoveUsed,  kSeen};
   return kEvents;
}

const std::vector<std::string>& condition_words()
{
   static const std::vector<std::string> kWords = {kSeen, kCaught};
   return kWords;
}

const json::Object& check_keys(const json::Value& value, const std::string& part, const std::string& where)
{
   const json::Object* found = value.object();

   if (found == nullptr)
   {
      refuse(where, ": expected an object");
   }

   const std::set<std::string>& allowed = keys_of(part);
   std::vector<std::string> unknown;

   for (const std::string& key : found->keys())
   {
      if (!allowed.contains(key))
      {
         unknown.push_back(key);
      }
   }

   if (!unknown.empty())
   {
      std::ranges::sort(unknown);
      refuse(where, ": unknown key(s) ", join(unknown, ", "), " (allowed: ",
             join({allowed.begin(), allowed.end()}, ", "), ")");
   }

   return *found;
}

std::string name_in(const json::Object& from, const std::string& key, const std::string& where,
                    std::set<std::string>& taken)
{
   const std::string* name = from.text(key);

   if (name == nullptr || trimmed(*name).empty())
   {
      refuse(where, ": needs a ", key);
   }

   if (!taken.insert(*name).second)
   {
      refuse(where, ": ", key, " ", json::repr(*name), " given twice");
   }

   return *name;
}

int64_t integer(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where)
{
   const int64_t* number = value.integer();

   if (number == nullptr || *number < lowest || *number > highest)
   {
      refuse(where, ": expected an integer ", lowest, " to ", highest, ", got ", json::repr(value));
   }

   return *number;
}

json::Array list_of(const json::Value& value, size_t least, size_t most, const std::string& rule)
{
   json::Value given = value.is_null() ? json::Value(json::Array()) : value;
   const json::Array* found = given.array();

   if (found == nullptr || found->size() < least || found->size() > most)
   {
      throw ManifestError(rule);
   }

   return *found;
}

bool is_rising(const std::vector<int64_t>& numbers)
{
   return std::ranges::adjacent_find(numbers, std::ranges::greater_equal()) == numbers.end();
}

bool are_unique_texts(const json::Array& list)
{
   std::vector<std::string> texts = list.texts();
   return texts.size() == list.size() && std::set(texts.begin(), texts.end()).size() == texts.size();
}

std::string listed(const std::vector<std::string>& names, const std::string& missing)
{
   return names.empty() ? missing : join(names, ", ");
}

} // namespace jasper::bestiaries
