/// @file
/// How the creatures of a battle grow: transformations, forms and training.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/checks.h"
#include "compilers/battles/when_scope.h"
#include "compilers/rulesets/formula_node.h"

namespace jasper::battles
{

/// A condition over a creature's record, such as when it transforms.
struct GrowthRule
{
   FormulaNode tree;
   std::string expr;                        ///< Its text.
   int triggers;                            ///< On which triggers it can hold, a bit each.
   std::shared_ptr<const WhenScope> scope;  ///< What its names mean.
   std::string owner;                       ///< What it is for, for the messages.

   /// @return whether it holds for these values
   bool holds(const Values& values) const;
};

struct TransformInfo
{
   int into;
   std::string into_name;
   int also;                                ///< A creature made beside it, or kNone16.
   std::optional<std::string> also_name;
   int rule;
   bool takes_item;
   int triggers;
};

struct FormInfo
{
   std::string name;
   int name_id;
   std::vector<int> base_stats;
   std::vector<int> types;
   std::vector<int> passives;
   uint32_t front;
   uint32_t back;
   std::optional<int> rule = {};            ///< The rule that gives the form; nothing: only logic does.
   int triggers = 0;
};

struct SpeciesGrowth
{
   std::string name;
   std::vector<TransformInfo> transforms;
   std::vector<FormInfo> forms;
   std::optional<int> base_rule;            ///< The rule that gives the creature its own form back.
   int base_triggers;
};

struct TransformationInfo
{
   std::vector<ContextValue> contexts;
   int cancel;                              ///< The triggers a player may stop a transformation on, a bit each.
   bool learn;                              ///< Whether moves are learned after one.
   std::optional<int> form_role;
   std::optional<std::string> form_role_name;
   bool form_stored;
   json::Value blocked;                     ///< The condition that stops every transformation.
};

struct TrainingInfo
{
   std::string gain;                        ///< The formula of what a stat gains.
   int stat_cap;
   int total_cap;
   std::vector<int> yields;                 ///< The species field each stat gains from, or kNone8.
   std::optional<std::string> point;        ///< The point whose handlers change the gain.
};

struct GrowthInfo
{
   TransformationInfo transformation;
   std::optional<TrainingInfo> training;
   std::vector<GrowthRule> rules;
   std::vector<SpeciesGrowth> species;
   std::vector<std::string> form_names;
   std::optional<int> blocked;              ///< The number of the rule that stops transformations.
   std::vector<std::string> rederive;       ///< The roles to compute again after one.
   std::shared_ptr<WhenScope> scope;

   /// @return whether anything reads a species field
   bool reads_fields() const;

   /// Adds a rule.
   /// @return its number
   int add(GrowthRule rule);
};

} // namespace jasper::battles
