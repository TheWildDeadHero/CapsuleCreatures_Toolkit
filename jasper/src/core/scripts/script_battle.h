/// @file
/// What a game's scripts take from its battle manifest: names, roles, and the things that bring their own scripts and
/// variables.
#pragma once

#include <array>
#include <compare>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace jasper
{

/// A flag, variable, script or native by name.
struct ScriptName
{
   enum class Kind
   {
      Flag,
      Variable,
      Script,
      Native,
   };

   Kind kind;
   std::string name;

   auto operator<=>(const ScriptName&) const = default;

   /// The word of a kind in sources and messages.
   static const char* word_of(Kind kind);
};

struct ScriptBattle
{
   /// A role of a party record.
   struct Role
   {
      std::string name;
      int id;
      int width;   ///< Bits of an element.
      int count;   ///< How many elements it has.
   };

   /// A timed effect of the field. It counts down in a variable of its own.
   struct FieldEffect
   {
      std::string name;
      std::string label;
      std::optional<std::string> expiry;   ///< The message when it ends.
      int unit;                            ///< The engine's number for its unit.
      int stacking;                        ///< The engine's number for how it stacks.
      int flags;

      std::string variable() const;
      std::string end_script() const;
   };

   /// An effect that runs every few steps. It counts them in a variable of its own.
   struct StepEffect
   {
      std::string name;
      std::string label;
      int every;
      std::optional<std::string> script;   ///< The script that runs when it did something.
      int damage;                          ///< The engine's number for its damage.
      std::vector<int> messages;           ///< The engine's numbers for its messages.

      std::string variable() const;
   };

   /// Something party members can do in the field.
   struct FieldAction
   {
      /// What it can be used on, in the engine's order.
      enum class Target
      {
         None,
         Behavior,
         Object,
         Tag,
      };

      /// The words of the targets, and the world's list that names each kind.
      static constexpr std::array<const char*, 4> kTargets = {"none", "behavior", "object", "tag"};
      static constexpr std::array<const char*, 4> kLists = {"", "behaviors", "object_kinds", "map_tags"};

      std::string name;
      std::string label;
      Target target;
      std::string target_name;
      std::string script;
      std::optional<std::string> question;   ///< Asked before its script runs.
      std::string requirement;               ///< An expression.

      std::string asking_script() const;
   };

   /// A way to combine creatures.
   struct CombineMethod
   {
      std::string name;
      int least_inputs;
      int most_inputs;
      bool offers_results;           ///< Whether the player picks the result.
      bool takes_from_boxes;         ///< Whether inputs may come out of the boxes.
      std::vector<bool> are_items;   ///< Per input whether it is an item rather than a creature.
   };

   /// Eggs, and the nurseries they come from.
   struct Eggs
   {
      static constexpr const char* kMember = "egg_member";

      bool has_eggs = false;
      std::vector<std::string> nurseries;
      std::optional<std::string> hatch_script;
   };

   /// Contacts and calls.
   struct Calls
   {
      static constexpr const char* kMethod = "call_method";
      static constexpr const char* kContact = "call_contact";

      /// The events with scripts, in the engine's order.
      static constexpr std::array<const char*, 3> kEvents = {"ring", "arrive", "lose"};

      std::vector<std::string> lists;

      /// The methods, and whether the contacts call the player with them.
      std::vector<std::pair<std::string, bool>> methods;
      std::map<std::string, std::string> scripts;
   };

   /// The scripts manifest's key of a record layout file (capsule.record-layout/1): the creatures' record of a game
   /// without battle data.
   static constexpr const char* kLayoutKey = "record_layout";

   /// Party members of a team without a battle manifest.
   static constexpr int kPartySize = 6;

   /// What scripts know without a battle manifest: the engine's own roles.
   ScriptBattle();

   /// A role, or null.
   const Role* role(const std::string& name) const;

   /// The flags and variables expressions read as "flag.NAME" and "var.NAME", by first appearance.
   static std::vector<ScriptName> references(const std::vector<std::string>& expressions);

   std::vector<Role> roles;
   int party_size = kPartySize;
   bool has_layout = false;                         ///< Whether the roles come from the game's own record layout.
   std::optional<std::vector<std::string>> items;   ///< Nothing without a battle manifest.
   std::optional<std::vector<std::string>> shops;   ///< Nothing without a battle manifest.
   std::vector<FieldEffect> field_effects;
   std::vector<StepEffect> step_effects;
   std::vector<FieldAction> field_actions;
   std::vector<CombineMethod> combine_methods;
   Eggs eggs;
   Calls calls;

   /// The expressions of the combination methods, the nurseries and the calls: they may read flags and variables.
   std::vector<std::string> expressions;
};

} // namespace jasper
