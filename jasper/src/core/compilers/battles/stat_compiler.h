/// @file
/// Checks stats, stages, move categories and traits.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/checks.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper::battles
{

/// A stat.
struct StatInfo
{
   /// The flag of a stat that traits change.
   static constexpr int kTraitFlag = 1;

   std::string name;                    ///< Its name in the program.
   Codes label;                         ///< Its name in the game.
   std::string formula;                 ///< The ruleset's stat formula.
   bool pool;                           ///< Whether it is the pool (hit points).
   bool order;                          ///< Whether it decides who acts first.
   bool odds;                           ///< Whether it goes into the odds of effects.
   bool trait;                          ///< Whether traits change it.
   std::string transfer;                ///< The key that finds it in a record of another game.
   int stage = kNone8;                  ///< Its stage's number, or kNone8.
   std::optional<Bounds> bounds = {};   ///< What its value reaches in this battle, once the formulas are checked.

   /// Its flags in the engine's table.
   int flags() const;
};

/// A stage.
struct StageInfo
{
   std::string name;     ///< Its name in the program.
   Codes label;          ///< Its name in the game.
   StageScale scale;     ///< How it changes a value; its kind and range are there too.
   int stat;             ///< Its stat's number, or kNone8.
   int formula_id;       ///< The number of its formula among the stages' formulas, or kNone8.

   /// Its kind's number.
   int kind_id() const;
};

/// A move category: its stats' numbers (kNone8 for none).
struct CategoryInfo
{
   int offense;
   int defense;

   /// Whether its moves do damage.
   bool is_damaging() const;

   /// Its flags in the engine's table.
   int flags() const;
};

/// A trait.
struct TraitInfo
{
   Codes name;
   std::vector<int> percent;   ///< Each stat's percentage.
};

namespace stat_compiler
{

/// The structure's keys of the categories hits and moves of each type have.
inline constexpr const char* kHitCategoryKey = "hit_category_by_type";
inline constexpr const char* kCategoryByTypeKey = "category_by_type";

/// The kinds of stages, by number.
const std::vector<std::string>& stage_kinds();

/// Checks the stats; throws ManifestError, as all of these do.
std::vector<StatInfo> compile_stats(const json::Value& value, const Ruleset& ruleset, const std::string& ruleset_name,
                                    int most, const std::string& where, const BattleTexts& texts);

/// Checks the stages and notes each stat's.
std::vector<StageInfo> compile_stages(const json::Value& value, std::vector<StatInfo>& stats, const Ruleset& ruleset,
                                      const std::string& ruleset_name, int max_stats, const std::string& where,
                                      const BattleTexts& texts);

/// The number of the stage of a kind, or kNone8.
int stage_of_kind(const std::vector<StageInfo>& stages, const std::string& kind);

/// The number of the stat stage whose table all of them share, or kNone8.
int shared_stat_stage(const std::vector<StageInfo>& stages);

std::vector<CategoryInfo> compile_categories(const json::Array& entries, const std::vector<StatInfo>& stats,
                                             const std::string& where);

/// The category of each type's moves, or nothing when moves state their own.
std::optional<std::vector<int>> compile_category_by_type(const json::Value& value, const json::Array& types,
                                                         const json::Array& category_entries,
                                                         const std::vector<CategoryInfo>& categories,
                                                         const std::string& where,
                                                         const std::string& key = kCategoryByTypeKey);

/// The category of each type's hits in effect logic, or nothing.
std::optional<std::vector<int>> compile_hit_category_by_type(const json::Value& value, const json::Array& types,
                                                             const json::Array& category_entries,
                                                             const std::vector<CategoryInfo>& categories,
                                                             const std::optional<std::vector<int>>& by_type,
                                                             const std::string& where);

std::vector<TraitInfo> compile_traits(const json::Array& entries, const std::vector<StatInfo>& stats,
                                      const Ruleset& ruleset, const std::string& ruleset_name,
                                      const std::string& where, const BattleTexts& texts);

/// The number of a stat, or -1.
int index_of(const std::vector<StatInfo>& stats, const json::Value& name);

} // namespace stat_compiler

} // namespace jasper::battles
