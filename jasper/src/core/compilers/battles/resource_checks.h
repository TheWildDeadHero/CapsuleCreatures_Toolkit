/// @file
/// Checks what pools hold against the formulas, costs and roles that use them, and writes their formulas.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/content_info.h"
#include "compilers/battles/rules_compiler.h"

namespace jasper::battles
{

class ResourceChecks
{
public:
   static constexpr int kMaxFormulas = kNone8;

   /// The formulas the resources and costs name, in order; throws ManifestError.
   static std::vector<std::string> formula_names(const std::vector<ResourceInfo>& resources,
                                                 const std::vector<MoveInfo>& moves);

   static std::vector<std::string> write_formulas(const std::vector<std::string>& names);

   ResourceChecks(const std::vector<ResourceInfo>& resources, const std::vector<MoveInfo>& moves,
                  const Ruleset& ruleset, std::string ruleset_name, const RecordLayout& layout,
                  const RulesInfo& rules, const std::vector<StatInfo>& stats);

   /// @name Checks; all throw ManifestError
   ///@{
   void check_formulas() const;

   /// Refuses a role that is too narrow for the pool it keeps.
   void check_kept(const std::string& where) const;

   /// Refuses costs that can never be paid.
   void check_costs(const json::Array& entries, const std::string& where) const;
   ///@}

   /// What a pool can hold in this battle.
   int64_t reach(const ResourceInfo& pool) const;

   /// The most a pool can hold at all.
   int64_t cap(const ResourceInfo& pool) const;

private:
   void check_cost(int index, const MoveInfo& move, const MoveCost& cost, const std::string& where) const;
   Bounds raises_of(const ResourceInfo& pool) const;
   int64_t highest_max(const ResourceInfo& pool, const std::vector<MoveInfo>& among) const;
   void check_pool(const ResourceInfo& pool, int64_t most) const;
   void check_both(const Formula& formula, int64_t most, const std::string& what) const;
   void covers(const Formula& formula, size_t argument, const Bounds& need, const std::string& what) const;
   void within(const Formula& formula, const Bounds& range, const std::string& what) const;

   const std::vector<ResourceInfo>& resources_;
   const std::vector<MoveInfo>& moves_;
   const Ruleset& ruleset_;
   std::string ruleset_name_;
   const RecordLayout& layout_;
   const RulesInfo& rules_;
   const std::vector<StatInfo>& stats_;
   OrderedMap<Formula> formulas_;
};

} // namespace jasper::battles
