/// @file
/// A game's compiled scripts.
#pragma once

#include <cstdint>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "scripts/script_battle.h"
#include "scripts/script_error.h"

namespace jasper
{

/// An error or a warning of a script check.
struct ScriptDiagnostic
{
   bool is_error;
   std::string reason;
   ScriptPlace place;

   /// The whole message, with its place.
   std::string words() const;

   bool operator==(const ScriptDiagnostic&) const = default;
};

struct ScriptBank
{
   /// A record as the engine reads it: its fields, in order.
   using Record = std::vector<int64_t>;

   /// A script's code in the bank.
   struct Script
   {
      std::string name;
      int offset;
      int length;
      bool waits;
   };

   /// A variable's range and its place in a save.
   struct Variable
   {
      std::string name;
      int64_t lowest;
      int64_t highest;
      int offset;
      int lifetime;
      int bytes;
   };

   /// What starts a script on a map.
   struct Trigger
   {
      int script;
      int condition;          ///< The script that decides, or kNoScript.
      int first_dependency;
      int dependency_count;
      int kind;
   };

   /// A map's triggers.
   struct Map
   {
      std::string name;
      uint32_t key;
      int first_trigger;
      int trigger_count;
   };

   /// A placeholder of field texts as the engine reads it.
   struct Placeholder
   {
      std::string name;
      int kind;
      int slot;
      int64_t id;
      int text;
   };

   /// Stands for no script, and for no variable.
   static constexpr int kNoScript = 0xFFFF;

   std::vector<uint8_t> code;
   std::vector<Script> scripts;             ///< The scripts, then the conditions of triggers.
   int script_count = 0;                    ///< How many of them are scripts.
   std::vector<int> texts;
   std::vector<std::string> flags;          ///< By number.
   std::vector<int> first_flags;            ///< Per lifetime the first flag; the end last.
   std::vector<int> flag_bytes;             ///< Bytes of flags, per lifetime.
   std::vector<int> variable_bytes;         ///< Bytes of variables, per lifetime.
   std::vector<Variable> variables;
   std::vector<std::string> natives;
   std::vector<Map> maps;
   std::vector<Trigger> triggers;
   std::vector<int> dependencies;           ///< The flags and variables triggers read.
   std::vector<Placeholder> placeholders;
   int name_bytes = 0;
   std::set<std::string> self_switch_users; ///< The scripts that read or set switches of their own object.

   /// @name Records of field effects, step effects, field actions, flight points, eggs and calls
   ///@{
   std::vector<Record> field_effects;
   std::vector<Record> step_effects;
   std::vector<Record> field_actions;
   std::vector<std::pair<ScriptName, int>> requirements;
   std::vector<Record> flight_points;
   std::optional<Record> hatch;
   std::optional<Record> calls;
   ///@}
};

} // namespace jasper
