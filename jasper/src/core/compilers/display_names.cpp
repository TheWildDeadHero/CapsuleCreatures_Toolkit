/// @file
/// See display_names.h.
#include "compilers/display_names.h"

#include <map>
#include <set>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::display_names
{

bool duplicates_allowed(const json::Object& world)
{
   const json::Value& raw = world.get(kAdvancedKey);

   if (raw.is_null())
   {
      return false;
   }

   const json::Object* settings = raw.object();

   if (settings == nullptr)
   {
      throw ManifestError(message("world ", kAdvancedKey, ": an object of settings (", kDuplicatesKey, ")"));
   }

   std::set<std::string> unknown;

   for (const auto& [key, value] : *settings)
   {
      if (key != kDuplicatesKey)
      {
         unknown.insert(key);
      }
   }

   if (!unknown.empty())
   {
      throw ManifestError(message("world ", kAdvancedKey, ": unknown setting(s) ",
                                  join({unknown.begin(), unknown.end()}, ", "), " (the settings: ", kDuplicatesKey,
                                  ")"));
   }

   json::Value setting = settings->get(kDuplicatesKey, false);

   if (setting.flag() == nullptr)
   {
      throw ManifestError(message("world ", kAdvancedKey, " ", kDuplicatesKey, ": true or false"));
   }

   return *setting.flag();
}

std::optional<std::string> repeated(const std::vector<Shown>& shown)
{
   std::map<std::string, std::string> first;

   for (const auto& [owner, text] : shown)
   {
      auto [found, is_new] = first.try_emplace(text, owner);

      if (!is_new)
      {
         return message(owner, " shows the same name ", json::repr(text), " as ", found->second,
                        " (shown names repeat only with the world's \"", kAdvancedKey, "\": {\"", kDuplicatesKey,
                        "\": true})");
      }
   }

   return std::nullopt;
}

} // namespace jasper::display_names
