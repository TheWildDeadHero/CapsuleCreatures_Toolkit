/// @file
/// The stats of a battle's structure. A change of them goes into every species, the training, the stages and the
/// record's transfers.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/entry_tools.h"

namespace jasper::battle_edits
{

struct StatRow
{
   int index;
   std::string name;
   std::string label;
   std::optional<std::string> formula;
   bool pool;                            ///< Whether it is the pool (hit points).
   bool order;                           ///< Whether it decides who acts first.
   bool odds;                            ///< Whether it goes into the odds of effects.
   bool trait;                           ///< Whether traits change it.
   std::string transfer;                 ///< The key that finds it in a record of another game.
   std::optional<std::string> shorter;   ///< Its short name in the editor.
   std::optional<int> stage_index;
};

/// A stat to add; what is left out is like the first stat's.
struct NewStat
{
   std::string name;
   std::optional<std::string> label = {};
   std::optional<std::string> formula = {};
   std::optional<int> at = {};
};

namespace stats
{

inline constexpr const char* kKey = "stats";

/// @name A stat's flags and texts
///@{
inline constexpr const char* kPool = "pool";
inline constexpr const char* kOrder = "order";
inline constexpr const char* kOdds = "odds";
inline constexpr const char* kStage = "stage";
inline constexpr const char* kTrait = "trait";
inline constexpr const char* kFormula = "formula";
inline constexpr const char* kTransfer = "transfer";
inline constexpr const char* kShort = "short";
///@}

const std::vector<std::string>& flags();

std::vector<std::string> names(const BattleProject& project);
std::vector<StatRow> rows(const BattleProject& project);

/// How many stats some platforms can hold.
int most(const std::vector<std::string>& targets);

/// The stats other than the pool.
std::vector<std::string> damage_stats(const BattleProject& project);
std::optional<std::string> pool_stat(const BattleProject& project);

/// What platforms can't hold.
std::vector<std::string> limit_problems(const BattleProject& project, const std::vector<std::string>& targets);

/// What uses a stat; it says a new name for one.
std::vector<std::string> follow(const BattleProject& project, const std::string& old,
                                const NewName& name = std::nullopt);

/// @name Changes
/// They throw DocumentError.
///@{
/// @param targets  the platforms whose limits count; none for the usual ones
void add(const BattleProject& project, const NewStat& wanted, const std::vector<std::string>& targets = {});
void remove(const BattleProject& project, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);

/// @return how many places now say the new name
int rename(const BattleProject& project, const std::string& old, const std::string& name);

/// Sets a flag. The pool, the order and the odds are one stat's: another one's is taken off.
void set_flag(const BattleProject& project, const std::string& name, const std::string& flag, bool on);

/// Changes the label, formula, transfer key or short name. @param value  nothing for the usual one
void set_text(const BattleProject& project, const std::string& name, const std::string& key,
              const std::optional<std::string>& value);
///@}

} // namespace stats
} // namespace jasper::battle_edits
