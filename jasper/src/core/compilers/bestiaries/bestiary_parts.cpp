/// @file
/// See bestiary_parts.h.
#include "compilers/bestiaries/bestiary_parts.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/encounter_compiler.h"
#include "compilers/world_tree.h"
#include "json/json_text.h"

namespace jasper::bestiaries
{

namespace
{

constexpr size_t kMaxEntries = UINT16_MAX;
constexpr size_t kMaxAreas = UINT16_MAX - 1;
constexpr size_t kMaxDexes = 32;
constexpr size_t kMaxTiers = 32;

std::vector<RarityTier> read_tiers(const json::Value& value, const std::string& where)
{
   if (value.is_null())
   {
      return {};
   }

   json::Array given =
      list_of(value, 1, kMaxTiers, message(where, ": lists 1 to ", kMaxTiers, " tiers, most common first"));
   std::set<std::string> taken;
   std::vector<RarityTier> found;

   for (size_t i = 0; i < given.size(); i++)
   {
      std::string at = message(where, "[", i, "]");
      const json::Object& tier = check_keys(given[i], "tier", at);
      std::string name = name_in(tier, kName, at, taken);
      at += message(" (", name, ")");

      if (!tier.contains(kMin))
      {
         refuse(at, ": needs a min (the least share of a table, e.g. \"20%\", \"1/5\", 0.2 or 0)");
      }

      Fraction least = encounter_compiler::read_fraction(tier.get(kMin), at + " min");

      if (least.n > least.d)
      {
         refuse(at, ": min ", json::repr(tier.get(kMin)), " is above the whole table (1, \"100%\")");
      }

      if (!found.empty() && !found.back().least.is_above(least))
      {
         refuse(at, ": min must be below the tier before's (", found.back().name,
                "); tiers go from the most common to the rarest");
      }

      found.push_back({name, least});
   }

   return found;
}

std::optional<std::pair<std::string, std::string>> read_scope(const json::Value& value, const std::string& where)
{
   static const std::vector<std::string> kLevels = {WorldTree::kWorld, WorldTree::kRegion, WorldTree::kSubregion};

   if (value.is_null())
   {
      return std::nullopt;
   }

   const json::Object* scope = value.object();

   if (scope == nullptr || scope->size() != 1 || scope->begin()->second.text() == nullptr ||
       !contains(kLevels, scope->begin()->first))
   {
      refuse(where, ": scope is {\"world\" | \"region\" | \"subregion\": a level's name}");
   }

   return std::pair(scope->begin()->first, *scope->begin()->second.text());
}

/// The numbers of the entries a dex lists.
std::vector<int> read_listed(const json::Value& value, const std::vector<Entry>& entries, const std::string& where)
{
   json::Array keys =
      list_of(value, 1, SIZE_MAX, where + ": entries is \"all\" or a list of entry keys");
   std::vector<int> found;

   for (const json::Value& key : keys)
   {
      int number = place_of_entry(entries, key) + 1;

      if (number == 0)
      {
         refuse(where, ": unknown entry ", json::repr(key));
      }

      if (std::ranges::find(found, number) != found.end())
      {
         refuse(where, ": entry ", json::repr(key), " listed twice");
      }

      found.push_back(number);
   }

   return found;
}

} // namespace

int RarityTier::of(const Fraction& share, const std::vector<RarityTier>& tiers)
{
   int place = place_of_first(tiers, [&](const RarityTier& tier) { return !tier.least.is_above(share); });
   return place >= 0 ? place : count_of(tiers) - 1;
}

std::vector<Entry> read_entries(const json::Value& value, const std::string& where)
{
   json::Array given =
      list_of(value, 1, kMaxEntries, message(where, ": entries lists 1 to ", kMaxEntries, " entries"));
   std::set<std::string> taken;
   std::vector<Entry> found;

   for (size_t i = 0; i < given.size(); i++)
   {
      std::string at = message(where, ": entries[", i, "]");
      const json::Object& entry = check_keys(given[i], "entry", at);
      std::string key = name_in(entry, kKey, at, taken);
      const json::Value& species = entry.get(kSpecies);

      if (!species.is_null() && (species.text() == nullptr || trimmed(*species.text()).empty()))
      {
         refuse(at, " (", key, "): species names a species of the battle manifest");
      }

      found.push_back({key, species.is_null() ? std::nullopt : std::optional(*species.text())});
   }

   return found;
}

std::vector<Area> read_areas(const json::Value& value, const std::string& where,
                             const std::vector<std::string>* world_maps)
{
   json::Array given = list_of(value, 0, kMaxAreas, message(where, ": areas lists up to ", kMaxAreas, " areas"));
   std::set<std::string> taken;
   std::vector<Area> found;

   for (size_t i = 0; i < given.size(); i++)
   {
      std::string at = message(where, ": areas[", i, "]");
      const json::Object& area = check_keys(given[i], "place", at);
      std::string name = name_in(area, kName, at, taken);
      json::Value maps = area.get(kMaps, json::Array());
      at += message(" (", name, ")");

      if (maps.array() == nullptr || !are_unique_texts(*maps.array()))
      {
         refuse(at, ": maps lists the world's map names, each once");
      }

      for (const std::string& map : maps.array()->texts())
      {
         if (world_maps != nullptr && !contains(*world_maps, map))
         {
            refuse(at, ": unknown map ", json::repr(map), " (the world's: ", join(*world_maps, ", "), ")");
         }
      }

      found.push_back({name, maps.array()->texts()});
   }

   return found;
}

std::vector<Dex> read_dexes(const json::Value& value, const std::vector<Entry>& entries, const std::string& where)
{
   json::Value stated =
      value.is_null() ? json::Value(json::Array{json::Object{{kName, kAll}, {kEntries, kAll}}}) : value;
   json::Array given = list_of(stated, 1, kMaxDexes, message(where, ": dexes lists 1 to ", kMaxDexes, " dexes"));
   std::set<std::string> taken;
   std::vector<Dex> found;

   for (size_t i = 0; i < given.size(); i++)
   {
      std::string at = message(where, ": dexes[", i, "]");
      const json::Object& dex = check_keys(given[i], "dex", at);
      std::string name = name_in(dex, kName, at, taken);
      at += message(" (", name, ")");
      Dex made = {.name = name, .entries = std::nullopt, .scope = read_scope(dex.get(kScope), at)};
      json::Value listed = dex.get(kEntries, kAll);

      if (listed.is(kHabitat))
      {
         if (!made.scope)
         {
            refuse(at, ": entries \"", kHabitat, "\" needs a scope");
         }

         made.entries = std::vector<int>();
         made.is_from_habitat = true;
      }
      else if (!listed.is(kAll))
      {
         made.entries = read_listed(listed, entries, at);
      }

      found.push_back(std::move(made));
   }

   return found;
}

std::vector<Function> read_functions(const json::Value& value, const std::string& where)
{
   json::Array given = list_of(value, 0, SIZE_MAX, where + ": functions is a list");
   std::set<std::string> taken;
   std::vector<Function> found;

   for (size_t i = 0; i < given.size(); i++)
   {
      std::string at = message(where, ": functions[", i, "]");
      const json::Object* function = given[i].object();

      if (function == nullptr)
      {
         refuse(at, ": expected an object");
      }

      std::string name = name_in(*function, kName, at, taken);
      std::string kind = function->text_or(kKind, "");
      std::string named = message(at, " (", name, ")");

      if (!contains(function_kinds(), kind))
      {
         refuse(named, ": kind must be one of ", join(function_kinds(), ", "));
      }

      check_keys(given[i], kind, at);

      if (function_of(found, kind) != nullptr)
      {
         refuse(named, ": a bestiary has at most one ", kind, " function");
      }

      std::vector<RarityTier> tiers =
         kind == kHabitat ? read_tiers(function->get(kTiers), named + " tiers") : std::vector<RarityTier>();
      found.push_back({name, kind, std::move(tiers), *function});
   }

   return found;
}

const Function* function_of(const std::vector<Function>& functions, const std::string& kind)
{
   auto found = std::ranges::find(functions, kind, &Function::kind);
   return found != functions.end() ? &*found : nullptr;
}

int place_of_entry(const std::vector<Entry>& entries, const json::Value& key)
{
   return place_of_first(entries, [&](const Entry& entry) { return key.is(entry.key); });
}

} // namespace jasper::bestiaries
