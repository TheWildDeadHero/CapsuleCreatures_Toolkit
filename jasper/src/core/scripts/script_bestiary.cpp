/// @file
/// See script_bestiary.h.
#include "scripts/script_bestiary.h"

#include <algorithm>

namespace jasper
{

ScriptBestiary::Names ScriptBestiary::names(Space space) const
{
   Names found;

   switch (space)
   {
   case Space::Entries:
      found = entries;
      break;

   case Space::Parameters:
      found = parameters;
      break;

   case Space::Areas:
      found = areas;
      break;

   case Space::Dexes:
      found = dexes;
      break;

   case Space::Subjects:
      found = parameters;
      found.insert(found.end(), functions.begin(), functions.end());
      break;

   case Space::SavedParameters:
      for (const std::string& name : saved_parameters)
      {
         auto parameter = std::ranges::find(parameters, name, &Names::value_type::first);

         if (parameter != parameters.end())
         {
            found.push_back(*parameter);
         }
      }

      break;
   }

   return found;
}

const char* ScriptBestiary::word_of(Space space)
{
   switch (space)
   {
   case Space::Entries:
      return "entry";

   case Space::Parameters:
      return "parameter";

   case Space::Areas:
      return "area";

   case Space::Dexes:
      return "dex";

   case Space::Subjects:
      return "parameter or function";

   case Space::SavedParameters:
      return "save parameter";
   }

   return "";
}

} // namespace jasper
