/// @file
/// The words of the script language, for one engine.
#pragma once

#include <map>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"
#include "scripts/script_machine.h"

namespace jasper
{

class ScriptLanguage
{
public:
   using Words = std::vector<std::string>;

   /// Words with a number of each, in the engine's order.
   using Numbered = std::vector<std::pair<std::string, int>>;

   /// How a variable is kept.
   struct Type
   {
      int bytes;
      int64_t highest;   ///< Its highest value.
   };

   explicit ScriptLanguage(ScriptMachine machine);

   ScriptMachine machine;   ///< The table the words come from.

   Words compares;
   Words lifetimes;
   Words triggers;
   Words transitions;
   std::map<std::string, json::Value> queries;   ///< With what each asks about an object, if it does.
   Words warp_slots;
   Words encounter_kinds;
   Words encounter_fields;
   Numbered encounter_sides;
   Numbered encounter_texts;
   Numbered encounter_bits;
   Words party_kinds;
   Words dex_kinds;
   Words plot_kinds;
   std::set<std::string> plot_answers;           ///< The kinds that answer.
   Words member_fields;
   std::map<std::string, int> message_flags;
   std::map<std::string, int> object_words;
   Numbered sounds;                              ///< With how many operands each takes.
   std::set<std::string> keywords;               ///< Words that cannot name anything.

   static const std::map<std::string, Type> kTypes;

   /// Triggers with a condition.
   static const std::set<std::string> kConditionTriggers;
   static const Words kDirections;
   static const Words kFaces;
   static const Words kMessageBoxes;
   static const Words kMessagePositions;
   static const std::set<std::string> kAssignments;
   static const std::set<std::string> kLevels;
   static const std::set<std::string> kSelfSwitches;

   /// The first words of the statements script_fields.cpp reads.
   static const Words kFieldStatements;

   /// The warp transition when a statement names none.
   static constexpr const char* kDefaultTransition = "default";
};

} // namespace jasper
