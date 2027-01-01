/// @file
/// Checks the resources moves are paid with: hit points, uses, energy.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/stat_compiler.h"
#include "compilers/battles/turn_compiler.h"

namespace jasper::battles
{

/// A resource.
struct ResourceInfo
{
   static constexpr const char* kMove = "move";

   /// The scopes and what an empty pool does, by number.
   static const std::vector<std::string>& scopes();
   static const std::vector<std::string>& empty_rules();

   std::string name;
   Codes label;
   bool of_moves;                                  ///< Whether every move has its own pool.
   bool faints;                                    ///< Whether its holder faints when it is empty.
   int stat = kNone8;                              ///< The stat that is its maximum, or kNone8.
   std::optional<std::string> base_field = {};     ///< The move's key with its base.
   std::optional<std::string> max = {};            ///< The formula of its maximum.
   int raises = kNone8;                            ///< The role with the raises of its maximum, or kNone8.
   std::optional<std::string> raises_name = {};
   int persist = kNone8;                           ///< The role that keeps it between battles, or kNone8.
   std::optional<std::string> persist_name = {};
   int regen = 0;                                  ///< What comes back each turn.
   std::optional<std::string> regen_formula = {};
   int slot = kNone8;                              ///< Its place among the pools of its scope; kNone8: hit points.

   int scope() const;
   const std::string& scope_name() const;

   /// The most a pool holds.
   int64_t storage_max() const;
};

/// What a move takes of a resource.
struct MoveCost
{
   int resource;
   int amount;
   std::optional<std::string> formula;
};

class ResourceCompiler
{
public:
   static constexpr int kDefaultCost = 1;

   /// An engine role that can keep a pool, with the scope of that pool.
   struct StorageRole
   {
      std::string role;
      std::string scope;
   };

   static const std::vector<StorageRole>& engine_storage_roles();

   /// The arguments of the formulas of a use ("max", "regen" or "cost").
   static const std::vector<std::string>& formula_arguments(const std::string& use);

   /// The keys of a move besides the bases of its pools.
   static const Keys& move_fields();

   /// The keys of moves that are bases of pools.
   static Keys base_fields(const std::vector<ResourceInfo>& resources);

   /// The bases of a move's own pools; throws ManifestError.
   static std::vector<int> bases(const json::Object& move, const std::vector<ResourceInfo>& resources,
                                 const std::string& where);

   ResourceCompiler(const Ruleset& ruleset, std::string ruleset_name);

   /// Checks the resources; throws ManifestError.
   std::vector<ResourceInfo> compile(const json::Value& value, const std::vector<StatInfo>& stats,
                                     const RecordLayout& layout, const TurnInfo& turn, const PlatformLimits& limits,
                                     const std::string& where, const BattleTexts& texts) const;

   /// What a move costs; throws ManifestError.
   std::vector<MoveCost> cost(const json::Object& move, const std::vector<ResourceInfo>& resources,
                              const std::string& where) const;

private:
   /// An amount, or the formula that gives it.
   struct Amount
   {
      int number = 0;
      std::optional<std::string> formula = {};
   };

   ResourceInfo resource(const json::Object& given, const std::vector<ResourceInfo>& others,
                         const std::vector<StatInfo>& stats, const std::string& pool, const RecordLayout& layout,
                         const std::string& place, const BattleTexts& texts) const;
   void of_a_move(ResourceInfo& one, const json::Object& given, const std::vector<ResourceInfo>& others,
                  const RecordLayout& layout, const std::string& place) const;
   Amount amount(const json::Value& value, const std::string& use, int64_t lowest, int64_t highest,
                 const std::string& where) const;
   std::string named_formula(const json::Value& name, const std::string& use, const std::string& where) const;

   OrderedMap<Formula> named_;
   std::string ruleset_name_;
};

} // namespace jasper::battles
