/// @file
/// The scripts, flags and variables of the world's scripts manifest, which its events, objects and rules name.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>

#include "json/value.h"

namespace jasper
{

struct WorldNames
{
   /// Numbers by name.
   using Numbers = std::map<std::string, int>;

   /// A variable's number and the values it may hold.
   struct Variable
   {
      int id;
      int64_t lowest;
      int64_t highest;
   };

   std::optional<Numbers> scripts;              ///< Nothing when the world names no scripts manifest.
   Numbers flags;
   std::map<std::string, Variable> variables;
   std::string source;                          ///< The manifest's file name, for messages.
   std::set<std::string> self_scripts;          ///< Scripts that use self switches, directly or through calls.
   std::set<std::string> waiting;               ///< Scripts that may wait, directly or through calls.
   bool takes_any = false;                      ///< Whether any name counts: its script may be written later.

   /// @name What a value names; throws ManifestError when it names none
   ///@{
   int script(const json::Value& value, const std::string& where) const;
   int flag(const json::Value& value, const std::string& where) const;
   const Variable& variable(const json::Value& value, const std::string& where) const;
   ///@}
};

} // namespace jasper
