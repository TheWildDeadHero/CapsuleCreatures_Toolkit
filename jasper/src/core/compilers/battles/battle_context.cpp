/// @file
/// See battle_context.h.
#include "compilers/battles/battle_context.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battles::battle_context
{

namespace
{

constexpr int kMaxMethods = 16;
constexpr int kMaxNames = 254;

/// Whether a text is a letter with letters, digits, "_", "-" and spaces after it.
bool is_context_name(const std::string& name)
{
   auto is_letter = [](char c) { return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'); };
   return !name.empty() && is_letter(name.front()) && std::ranges::all_of(name, [&](char c)
   {
      return is_letter(c) || (c >= '0' && c <= '9') || c == '_' || c == '-' || c == ' ';
   });
}

std::vector<std::string> names_in(const json::Value& value, int most, const std::string& place)
{
   const json::Array* names = value.array();

   if (names == nullptr || count_of(*names) > most)
   {
      refuse(place, ": a list of at most ", most, " names");
   }

   for (size_t i = 0; i < names->size(); i++)
   {
      const json::Value& name = (*names)[i];

      if (name.text() == nullptr || !is_context_name(*name.text()))
      {
         refuse(place, "[", i, "]: a name (a letter first), got ", quote(name));
      }
   }

   std::vector<std::string> found = names->texts();

   if (distinct(found).size() != found.size())
   {
      refuse(place, ": a name is given twice");
   }

   return found;
}

} // namespace

const std::vector<std::pair<std::string, int>>& lists()
{
   static const std::vector<std::pair<std::string, int>> kLists = {
      {kEncounterMethods, kMaxMethods}, {kMapKinds, kMaxNames}, {kBattleKinds, kMaxNames}, {kTimesOfDay, kMaxNames}};
   return kLists;
}

NameLists compile(const json::Value& value, const std::vector<std::string>& clock_periods, const std::string& where)
{
   std::string place = message(where, ": ", kKey);
   std::vector<std::string> keys = mapped(lists(), [](const auto& list) { return list.first; });
   json::Object given;

   if (value.object() != nullptr)
   {
      given = *value.object();
   }
   else if (!value.is_null())
   {
      refuse(place, ": an object of name lists (", join(keys, ", "), ")");
   }

   check_keys(given, Keys(keys.begin(), keys.end()), place);
   NameLists names;

   for (const auto& [key, most] : lists())
   {
      names[key] = names_in(given.get(key, json::Array()), most, place + "." + key);
   }

   if (!given.contains(kTimesOfDay))
   {
      names[kTimesOfDay] = clock_periods;
   }

   return names;
}

void check_world(const NameLists& names, const NameLists& world, const std::string& where)
{
   for (const char* key : {kEncounterMethods, kMapKinds})
   {
      auto given = names.find(key);
      auto own = world.find(key);

      if (given != names.end() && !given->second.empty() && own != world.end() && given->second != own->second)
      {
         refuse(where, ": the battle structure's ", kKey, ".", key, " (", join(given->second, ", "),
                ") must be the world's ", key, " in its order (", listed(own->second), ")");
      }
   }
}

std::vector<std::string> write_ids(const NameLists& names, const std::string& source)
{
   const std::vector<std::string>& kinds = names.at(kBattleKinds);

   if (kinds.empty())
   {
      return {};
   }

   std::vector<std::string> lines;
   std::vector<std::string> seen;

   for (const std::string& kind : kinds)
   {
      std::string constant = "BATTLE_KIND_" + ident(kind);

      if (contains(seen, constant))
      {
         refuse(source, ": two battle kinds give the identifier ", constant);
      }

      lines.push_back(message("inline constexpr uint8_t ", constant, " = ", seen.size(), ";"));
      seen.push_back(constant);
   }

   lines.push_back(message("inline constexpr int NUM_BATTLE_KINDS = ", kinds.size(), ";"));
   lines.emplace_back();
   return lines;
}

} // namespace jasper::battles::battle_context
