/// @file
/// See world_names.h.
#include "compilers/world_names.h"

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The entry a value names.
/// @param is_there         whether the world names a scripts manifest at all
/// @param without_scripts  the message when it does not
template <typename Found>
const Found& find(const json::Value& value, const std::map<std::string, Found>& table, bool is_there,
                  const std::string& kind, const std::string& without_scripts, const std::string& source,
                  const std::string& where)
{
   if (!is_there)
   {
      throw ManifestError(message(where, ": ", without_scripts));
   }

   auto found = value.text() != nullptr ? table.find(*value.text()) : table.end();

   if (found == table.end())
   {
      throw ManifestError(message(where, ": unknown ", kind, " ", json::repr(value), " (in ", source, ")"));
   }

   return found->second;
}

int any(const json::Value& value, const std::string& missing, const std::string& where)
{
   if (value.text() == nullptr || value.text()->empty())
   {
      throw ManifestError(message(where, ": ", missing));
   }

   return 0;
}

} // namespace

int WorldNames::script(const json::Value& value, const std::string& where) const
{
   if (takes_any)
   {
      return any(value, "a rule names its script", where);
   }

   static const Numbers kNoScripts;
   return find(value, scripts ? *scripts : kNoScripts, scripts.has_value(), "script",
               "events run scripts; name the scripts manifest in the world (\"scripts\")", source, where);
}

int WorldNames::flag(const json::Value& value, const std::string& where) const
{
   if (takes_any)
   {
      return any(value, "flag names a flag", where);
   }

   return find(value, flags, scripts.has_value(), "flag",
               "flags come from the scripts manifest; name it in the world (\"scripts\")", source, where);
}

const WorldNames::Variable& WorldNames::variable(const json::Value& value, const std::string& where) const
{
   return find(value, variables, scripts.has_value(), "variable",
               "variables come from the scripts manifest; name it in the world (\"scripts\")", source, where);
}

} // namespace jasper
