/// @file
/// The settings of a scripts manifest.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"
#include "scripts/script_machine.h"

namespace jasper
{

struct ScriptSettings
{
   static constexpr const char* kSchema = "capsule.scripts/1";

   /// A box that shows a variable beside the messages.
   struct Counter
   {
      std::string name;
      std::string variable;
      std::string label;
   };

   /// A statistic: kept in a variable, or by the engine.
   struct Stat
   {
      std::string name;
      std::optional<std::string> variable;
   };

   /// A switch of the script machine: its values with the engine's bits, the engine's own behavior first.
   struct MachineSwitch
   {
      std::string name;
      std::vector<std::pair<std::string, int>> values;
   };

   static const std::vector<MachineSwitch>& machine_switches();

   /// The highest number the numbering of map objects may start from.
   static constexpr int kMaxObjectBase = 1;

   std::vector<std::string> sources;
   json::Value game;
   std::optional<json::Array> games;
   int stack_depth;
   int object_base;
   std::vector<std::string> name_kinds;
   std::vector<Counter> counters;
   std::vector<Stat> stats;
   int machine_flags;
   bool warns_unused;
   std::map<std::string, bool> glitches;

   /// Reads a manifest; throws ScriptError.
   static ScriptSettings read(const json::Object& manifest, const ScriptMachine& machine);

   /// The bits of a manifest's machine switches; throws ScriptError.
   static int read_machine_flags(const json::Value& value);
};

} // namespace jasper
