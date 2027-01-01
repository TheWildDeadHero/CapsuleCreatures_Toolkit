/// @file
/// Changes of a bestiary's entries and dexes; see bestiary_edits.h.
#include <algorithm>

#include "battles/entry_tools.h"
#include "bestiaries/bestiary_edits.h"
#include "bestiaries/edit_parts.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "text.h"

namespace jasper::bestiary_edits
{

namespace
{

using namespace parts;
namespace words = bestiaries;
using battle_edits::deny;
using words::kDexes;
using words::kEntries;
using words::kKey;
using words::kName;
using words::kSpecies;

constexpr const char* kDefaultDex = "national";

/// Dexes and research tasks with a list of entries: those lists.
std::vector<json::Array*> listers(json::Object& data)
{
   std::vector<json::Object*> owners = battle_edits::edit_objects(data, kDexes);
   append(owners, tasks(data));
   std::vector<json::Array*> found;

   for (json::Object* owner : owners)
   {
      if (json::Array* keys = owner->edit_array(kEntries))
      {
         found.push_back(keys);
      }
   }

   return found;
}

json::Value listed(const OptionalTexts& keys)
{
   return keys ? json::Value(json::Array::of(*keys)) : json::Value(words::kAll);
}

/// The keys of a dex, one of which is wanted.
std::vector<std::string> numbered(const Bestiary& bestiary, const std::string& name, const std::string& key)
{
   std::vector<std::string> keys = bestiary.dex_entries(name);

   if (!contains(keys, key))
   {
      deny("dex ", name, " does not number ", key);
   }

   return keys;
}

} // namespace

// -- entries ----------------------------------------------------------------------------------------------------------

int add_entry(Bestiary& bestiary, const std::string& key, const OptionalText& species, const Place& place)
{
   std::string name = clean(key, "entry");
   refuse_taken(bestiary.entry_keys(), name, "an entry");
   json::Object entry = {{kKey, name}};

   if (species && !species->empty())
   {
      entry.set(kSpecies, *species);
   }

   int at = 0;
   bestiary.change(message("Add entry ", name), [&](json::Object& data)
   {
      at = insert(data.array_or_new(kEntries), entry, place);
   });
   return at;
}

void remove_entry(Bestiary& bestiary, const std::string& key)
{
   bestiary.entry(key);
   bestiary.change(message("Remove entry ", key), [&](json::Object& data)
   {
      remove(data, kEntries, key, kKey);

      for (json::Array* keys : listers(data))
      {
         remove_text(*keys, key);
      }

      values(data).remove(key);
   });
}

int move_entry(Bestiary& bestiary, const std::string& key, int by)
{
   bestiary.entry(key);
   return swap(bestiary, message("Move entry ", key), kEntries, index_of(bestiary.entry_keys(), key), by);
}

void set_entry(Bestiary& bestiary, const std::string& key, const OptionalText& new_key, const OptionalText& species,
               bool clears_species)
{
   bestiary.entry(key);
   std::string name = new_key ? clean(*new_key, "entry") : key;

   if (name != key)
   {
      refuse_taken(bestiary.entry_keys(), name, "an entry");
   }

   bestiary.change(message("Entry ", key), [&](json::Object& data)
   {
      json::Object& entry = part(data, kEntries, key, kKey);

      if (clears_species)
      {
         entry.remove(kSpecies);
      }
      else if (species)
      {
         entry.set(kSpecies, *species);
      }

      if (name == key)
      {
         return;
      }

      entry.set(kKey, name);

      for (json::Array* keys : listers(data))
      {
         rename_text(*keys, key, name);
      }

      if (values(data).contains(key))
      {
         battle_edits::rename_key(values(data), key, name);
      }
   });
}

std::vector<std::string> fill_entries(Bestiary& bestiary)
{
   std::vector<std::string> missing =
      distinct(without(bestiary.species_names(), names_in(bestiary.entries(), kSpecies)));
   std::vector<std::string> added;

   if (missing.empty())
   {
      return added;
   }

   bestiary.change("Fill entries from the species", [&](json::Object& data)
   {
      std::vector<std::string> taken = bestiary.entry_keys();

      for (const std::string& species : missing)
      {
         added.push_back(Bestiary::key_for(species, taken));
         taken.push_back(added.back());
         data.array_or_new(kEntries).add(json::Object{{kKey, added.back()}, {kSpecies, species}});
      }
   });
   return added;
}

// -- dexes ------------------------------------------------------------------------------------------------------------

void add_dex(Bestiary& bestiary, const std::string& dex, const OptionalTexts& keys)
{
   std::string name = clean(dex, "dex");
   bestiary.change(message("Add dex ", name), [&](json::Object& data)
   {
      if (!data.contains(kDexes))
      {
         data.set(kDexes, json::Array{json::Object{{kName, kDefaultDex}, {kEntries, words::kAll}}});
      }

      refuse_taken(names_in(data.objects(kDexes)), name, "a dex");
      data.array_or_new(kDexes).add(json::Object{{kName, name}, {kEntries, listed(keys)}});
   });
}

void remove_dex(Bestiary& bestiary, const std::string& name)
{
   bestiary.dex(name);
   bestiary.change(message("Remove dex ", name), [&](json::Object& data) { remove(data, kDexes, name); });
}

void rename_dex(Bestiary& bestiary, const std::string& old, const std::string& new_name)
{
   std::string name = clean(new_name, "dex");
   bestiary.dex(old);

   if (name != old)
   {
      refuse_taken(names_in(bestiary.dexes()), name, "a dex");
   }

   bestiary.change(message("Rename dex ", old), [&](json::Object& data) { part(data, kDexes, old).set(kName, name); });
}

int move_dex(Bestiary& bestiary, const std::string& name, int by)
{
   bestiary.dex(name);
   return swap(bestiary, message("Move dex ", name), kDexes, index_of(names_in(bestiary.dexes()), name), by);
}

void set_dex(Bestiary& bestiary, const std::string& name, const OptionalTexts& keys)
{
   bestiary.dex(name);
   bestiary.change(message("Dex ", name), [&](json::Object& data)
   {
      part(data, kDexes, name).set(kEntries, listed(keys));
   });
}

void add_to_dex(Bestiary& bestiary, const std::string& name, const std::string& key, const Place& place)
{
   bestiary.entry(key);
   std::vector<std::string> keys = bestiary.dex_entries(name);

   if (!bestiary.has_all_entries(name) && contains(keys, key))
   {
      deny("dex ", name, " numbers ", key, " already");
   }

   std::erase(keys, key);
   keys.insert(keys.begin() + std::clamp(place.value_or(count_of(keys)), 0, count_of(keys)), key);
   set_dex(bestiary, name, keys);
}

void remove_from_dex(Bestiary& bestiary, const std::string& name, const std::string& key)
{
   std::vector<std::string> keys = numbered(bestiary, name, key);
   std::erase(keys, key);
   set_dex(bestiary, name, keys);
}

int move_in_dex(Bestiary& bestiary, const std::string& name, const std::string& key, int by)
{
   std::vector<std::string> keys = numbered(bestiary, name, key);
   int from = index_of(keys, key);
   int to = from + by;

   if (to < 0 || to >= count_of(keys))
   {
      return from;
   }

   std::swap(keys[static_cast<size_t>(from)], keys[static_cast<size_t>(to)]);
   set_dex(bestiary, name, keys);
   return to;
}

} // namespace jasper::bestiary_edits
