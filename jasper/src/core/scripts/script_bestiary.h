/// @file
/// The names a game's bestiary gives scripts.
#pragma once

#include <map>
#include <string>
#include <utility>
#include <vector>

namespace jasper
{

struct ScriptBestiary
{
   /// What a name of a dex statement may name.
   enum class Space
   {
      Entries,
      Parameters,
      Areas,
      Dexes,
      Subjects,          ///< Parameters and functions.
      SavedParameters,
   };

   /// Names with their numbers.
   using Names = std::vector<std::pair<std::string, int>>;

   Names entries;
   Names parameters;
   Names functions;
   Names areas;
   Names dexes;
   std::vector<std::string> saved_parameters;   ///< The parameters a save keeps.
   std::map<std::string, int> constants;        ///< The constants of the bestiary's header.

   Names names(Space space) const;

   /// What a name of a space is called in messages.
   static const char* word_of(Space space);
};

} // namespace jasper
