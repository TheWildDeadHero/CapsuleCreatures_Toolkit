/// @file
/// The stages of a battle's structure: how far stats, accuracy, evasion and critical hits can be raised and lowered.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct StageRow
{
   int index;
   std::optional<std::string> name;
   bool is_named;                                 ///< Whether it has a name of its own, not its stat's.
   std::optional<std::string> kind;
   std::optional<std::string> stat;
   std::optional<std::string> label;
   bool is_labelled;
   std::optional<std::pair<int64_t, int64_t>> range;
   std::string mode;                              ///< stages::kTable, kFormula or kNone.
   std::optional<json::Array> table;
   std::optional<std::string> formula;
};

/// What a stage makes of a value.
struct StagePreview
{
   int stage;
   std::string how;
   std::string result;
};

/// A stage to add; what is left out is like the other stats' stages, or the engine's.
struct NewStage
{
   std::string kind;
   std::optional<std::string> name = {};
   std::optional<std::string> stat = {};
   std::optional<std::pair<int64_t, int64_t>> range = {};
   std::optional<int> at = {};
   std::optional<std::string> label = {};
};

namespace stages
{

inline constexpr const char* kKey = "stages";
inline constexpr const char* kStat = "stat";     ///< The kind of a stat's stage.
inline constexpr const char* kCrit = "crit";

/// @name How a stage scales a value
///@{
inline constexpr const char* kTable = "table";
inline constexpr const char* kFormula = "formula";
inline constexpr const char* kNone = "none";
///@}

const std::vector<std::string>& modes();

/// The stages' names in a battle's data.
std::vector<std::string> names(const json::Object& data);

/// How many stages some platforms can hold.
int most(const std::vector<std::string>& targets);

std::optional<std::string> kind_of(const json::Object& one);
std::optional<std::string> name_of(const json::Object& one);

/// A stat's stage, or null.
const json::Object* of_stat(const BattleProject& project, const std::optional<std::string>& stat);
std::vector<StageRow> rows(const BattleProject& project);

/// The named formulas that can scale by a stage.
std::vector<std::string> formula_choices(const BattleProject& project);

/// A table's entry as it is typed: "3/2".
std::string entry_text(const json::Value& value);

/// @name Changes
/// They throw DocumentError.
///@{
/// @param targets  the platforms whose limits count; none for the usual ones
void add(const BattleProject& project, const NewStage& wanted, const std::vector<std::string>& targets = {});
void remove(const BattleProject& project, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);

/// @return how many owners of effect logic named it
int rename(const BattleProject& project, const std::string& old, const std::string& name);
void set_label(const BattleProject& project, const std::string& name, const std::optional<std::string>& label);
void set_stat(const BattleProject& project, const std::string& name, const std::string& stat);
void set_range(const BattleProject& project, const std::string& name, int64_t low, int64_t high);
void set_mode(const BattleProject& project, const std::string& name, const std::string& mode,
              const std::optional<std::string>& formula = std::nullopt);
void set_entry(const BattleProject& project, const std::string& name, int64_t stage, const std::string& text);
///@}

/// @name What follows a change of the stats
///@{
void rename_stat(const BattleProject& project, const std::string& old, const std::string& name);
void drop_stat(const BattleProject& project, const std::string& stat);

/// The place for another stat's stage: behind the last one's.
int next_stat_index(const BattleProject& project);
///@}

/// What a stage makes of a value at each of its steps.
std::vector<StagePreview> preview(const BattleProject& project, const std::string& name, int64_t value);

} // namespace stages
} // namespace jasper::battle_edits
