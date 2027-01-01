/// @file
/// How the computer's parties choose: profiles made of rules.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/source_lines.h"
#include "json/value.h"

namespace jasper::battles
{

struct ItemFields;

struct AiRule
{
   int kind;        ///< Its place among all the kinds of rules.
   int first;
   int second;
};

struct AiProfile
{
   std::string name;
   std::vector<AiRule> rules;
   std::vector<AiRule> switching;
   std::vector<AiRule> items;
};

/// A number a rule takes.
struct AiArgument
{
   std::string key;
   bool is_second;
   int lowest;
   int highest;
   std::optional<int> usual;
};

struct AiProfiles
{
   /// The kinds of rules, with what each takes.
   using Kinds = std::vector<std::pair<std::string, std::vector<AiArgument>>>;

   static constexpr int kMaxProfiles = 32;
   static constexpr int kMaxRules = 16;
   static constexpr int kNoVeto = INT16_MIN;
   static constexpr const char* kPipeline = "ai_score";

   static const Kinds& rule_kinds();
   static const Kinds& switch_kinds();
   static const Kinds& item_kinds();
   static std::vector<std::string> every_kind();

   /// @return the profiles of a battle that gives none
   static json::Array implicit_profiles();

   /// @param pipelines  the ruleset's pipelines
   /// @param items      the battle's items
   static AiProfiles compile(const json::Value& value, const std::string& where,
                             const std::vector<std::string>& pipelines, const std::vector<std::string>& items);

   std::vector<std::string> names() const;

   /// @return the number of a party's profile
   int of_party(const json::Value& name, const std::string& where) const;

   /// Checks that the items the rules use can be used in battle.
   /// @param has_score  whether an item has logic that gives a score
   void check_items(const std::vector<std::optional<ItemFields>>& fields, const std::function<bool(int)>& has_score,
                    const std::vector<std::string>& item_names, const std::string& where) const;

   Lines write() const;

   std::vector<AiProfile> profiles;
   int usual = 0;                        ///< The profile of a party that names none.
   bool given = false;                   ///< Whether the battle has profiles of its own.
};

} // namespace jasper::battles
