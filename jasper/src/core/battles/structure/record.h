/// @file
/// The record of a creature in a battle's structure: its roles, its move slots and the size of a party.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "compilers/battles/record_layout.h"

namespace jasper::battle_edits
{

/// A role of the record as it is edited.
struct RoleRow
{
   int index;
   std::string name;
   bool is_custom = false;
   bool is_unknown = false;                          ///< Neither the engine's nor a custom one.
   bool is_former = false;                           ///< An engine role of old that is a custom one now.
   bool is_stored = true;                            ///< Whether the record holds it, or it is computed on read.
   bool is_required = false;
   std::optional<int> id = {};
   std::optional<int64_t> width = {};                ///< Bits per element.
   std::optional<int64_t> max_width = {};
   bool can_set_width = false;
   std::optional<int64_t> count = {};
   std::optional<int64_t> max_count = {};
   bool can_set_count = false;
   std::optional<battles::CountRule> rule = {};      ///< What its count follows, for an engine role.
   std::optional<int64_t> usual = {};                ///< Its value in a new record, for a custom one.

   /// The bits it takes in the record, or nothing when its shape is wrong.
   std::optional<int64_t> bits() const;

   /// "engine", "custom" or "unknown".
   std::string kind() const;
};

/// A compiled layout, or what is wrong with it.
struct CompiledLayout
{
   std::optional<battles::RecordLayout> layout = {};
   std::optional<std::string> problem = {};
};

/// A custom role to add.
struct NewRole
{
   std::string name;
   json::Value width;
   json::Value count = {};    ///< Null for one.
   json::Value usual = {};    ///< Null for 0.
   std::optional<int> at = {};
};

namespace record
{

inline constexpr const char* kKey = "monster_layout";

/// @name A role's values
///@{
inline constexpr const char* kWidth = "width";
inline constexpr const char* kCount = "count";
inline constexpr const char* kDefault = "default";
///@}

inline constexpr const char* kPartySize = "party_size";
inline constexpr const char* kMoveSlots = "move_slots";

/// Whether the structure gives the party size or the move slots itself.
bool states(const BattleProject& project, const std::string& setting);
int64_t move_slots(const BattleProject& project);
int64_t party_size(const BattleProject& project);

/// The largest party some platforms hold. @param targets  none for the usual ones
int64_t max_party_size(const std::vector<std::string>& targets);

std::vector<std::string> role_names(const BattleProject& project);

/// The engine's roles the record doesn't hold.
std::vector<std::string> free_roles(const BattleProject& project);
CompiledLayout compile(const BattleProject& project);

/// Compiles any layout for a number of stats.
CompiledLayout compile(const json::Value& layout, int stats);
std::vector<RoleRow> rows(const BattleProject& project);

/// The roles that are computed on read.
std::vector<std::string> unstored_roles(const BattleProject& project);

/// The highest value a role holds.
int64_t role_max(const BattleProject& project, const std::string& name);

/// The record's values a stat formula can read, each with its highest value.
std::vector<std::pair<std::string, int64_t>> stat_inputs(const BattleProject& project);

/// Throws DocumentError for a value the record can't hold.
void check_stat_input(const BattleProject& project, const std::string& input, const std::vector<int64_t>& values);

/// @name Changes
/// They throw DocumentError and change nothing when the layout then wouldn't compile.
///@{
void set_move_slots(const BattleProject& project, const json::Value& value);

/// @param targets  the platforms whose limits count; none for the usual ones
void set_party_size(const BattleProject& project, const json::Value& value,
                    const std::vector<std::string>& targets = {});
void add_engine_role(const BattleProject& project, const std::string& name, std::optional<int> at = std::nullopt);
void add_custom_role(const BattleProject& project, const NewRole& wanted);
void remove(const BattleProject& project, const std::string& name);
void move_to(const BattleProject& project, const std::string& name, int to);
void move(const BattleProject& project, const std::string& name, int by);

/// Renames a custom role in everything that uses it.
void rename(const BattleProject& project, const std::string& old, const std::string& name);

/// @param key    kWidth, kCount or kDefault
/// @param value  null for the usual one
void set(const BattleProject& project, const std::string& name, const std::string& key, const json::Value& value);

/// Why a role can't be computed on read, or nothing.
std::optional<std::string> stored_problem(const BattleProject& project, const std::string& name);
void set_stored(const BattleProject& project, const std::string& name, bool stored);
///@}

/// The layout to change, as an object that gives the party size and the move slots.
json::Object& object_form(const BattleProject& project);

/// Runs a change; throws DocumentError when a layout that compiled doesn't afterwards.
void kept_compiling(const BattleProject& project, const std::function<void()>& change);

} // namespace record
} // namespace jasper::battle_edits
