/// @file
/// Compiles the ways creatures are combined into another.
#pragma once

#include <memory>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/combine_tables.h"
#include "compilers/battles/value_scope.h"

namespace jasper::battles
{

struct BattleInfo;

class CombineCompiler
{
public:
   static constexpr const char* kKey = "combine_methods";
   static constexpr const char* kImmediate = "immediate";
   static constexpr const char* kNursery = "nursery";
   static constexpr const char* kEgg = "egg";
   static constexpr const char* kItem = "item";
   static constexpr const char* kQuantity = "quantity";
   static constexpr const char* kAfterwards = "afterwards";
   static constexpr const char* kHeld = "held_items";
   static constexpr const char* kFromBoxes = "from_boxes";
   static constexpr const char* kResultChooser = "result_chooser";
   static constexpr const char* kLists = "lists";
   static constexpr const char* kAny = "any";
   static constexpr const char* kEvery = "every";
   static constexpr const char* kIndex = "index";
   static constexpr const char* kDefaultLevel = "1";
   static constexpr int kDefaultCycleSteps = 256;
   static constexpr int kDefaultOutOf = 100;
   static constexpr int kMaxRules = 32;
   static constexpr int kMaxMoves = 32;
   static constexpr int kMaxSlotItems = 32;

   static const std::vector<std::string>& kinds();
   static const std::vector<std::string>& deliveries();
   static const std::vector<std::string>& afterwards();
   static const std::vector<std::string>& slot_afterwards();
   static const std::vector<std::string>& held_items();
   static const std::vector<std::string>& choosers();
   static const std::vector<std::string>& rule_kinds();
   static const std::vector<std::string>& pick_choices();
   static const std::vector<std::string>& pick_else();
   static const std::vector<std::string>& result_choosers();
   static const std::vector<std::string>& matcher_kinds();
   static const std::vector<std::string>& moments();

   /// @param battle   what was compiled before; conditions are added to its growth rules
   /// @param species  the creatures as the battle gives them
   static CombineInfo compile(BattleInfo& battle, const std::vector<MethodRecord>& records,
                              const json::Array& species, const BattleTexts& texts);

   /// @return each species' first stage
   static std::vector<int> first_stages(const BattleInfo& battle);

   /// @return what can be asked about a creature given to a combination
   static std::shared_ptr<const WhenScope> record_scope(const BattleInfo& battle);

private:
   CombineCompiler(BattleInfo& battle, CombineInfo& combine, const BattleTexts& texts);

   CombineMethod compile(const MethodRecord& method, const std::string& place);
   int add_condition(const std::string& text, const std::string& owner, const std::string& place);
   std::vector<CombineSlot> compile_slots(const MethodRecord& method, const std::string& after, ValueCompiler& values,
                                          const std::string& place);
   CombineSlot slot_of(const json::Object& slot, const std::string& after, const std::string& place) const;
   int item_number(const json::Value& name, const std::string& place) const;
   std::string held_rule(const json::Value& value, const std::string& kind, const std::string& place) const;
   std::vector<int> message_numbers(const json::Value& value, const std::string& place) const;
   int species_number(const json::Value& name) const;

   /// What the rules of a method share.
   struct RuleScope
   {
      const MethodRecord& method;
      const std::vector<CombineTable>& tables;
      ValueCompiler& values;
      bool offers;          ///< Whether several results are weighed against each other.
      std::string owner;
      std::string place;
   };

   CombineRule compile_rule(const json::Value& value, const RuleScope& scope);
   void compile_odds(CombineRule& rule, const json::Object& given, const RuleScope& scope) const;
   void compile_recipe(CombineRule& rule, const json::Object& given, const RuleScope& scope);
   CombineMatcher compile_matcher(const json::Value& value, const std::string& owner, const std::string& place);
   void compile_table_rule(CombineRule& rule, const json::Object& given, const RuleScope& scope) const;
   CombinePick compile_pick(const json::Value& value, ValueCompiler& values, const std::string& owner,
                            const std::string& place) const;

   BattleInfo& battle_;
   CombineInfo& combine_;
   const BattleTexts& texts_;
   GroupValues groups_;
};

} // namespace jasper::battles
