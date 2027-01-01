/// @file
/// The contact lists and call methods of a battle's structure: who can be called, how, and what a call changes.
#pragma once

#include <array>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/structure_words.h"
#include "compilers/battles/call_compiler.h"
#include "ordered_map.h"

namespace jasper::battle_edits
{

struct ContactRow
{
   std::string label;
   int64_t capacity;
   std::string accepts;   ///< The expression of whether a contact goes in.
};

/// A role a moment of a call changes.
struct CallChangeRow
{
   std::string moment;
   std::string role;
   std::string value;     ///< A number or an expression.

   bool operator==(const CallChangeRow&) const = default;
};

namespace calls
{

/// @name The two lists
///@{
inline constexpr const char* kLists = battles::CallCompiler::kLists;
inline constexpr const char* kMethods = battles::CallCompiler::kMethods;
///@}

/// @name The values of a contact list and a call method
///@{
inline constexpr const char* kCapacity = "capacity";
inline constexpr const char* kAccepts = "accepts";
inline constexpr const char* kList = "list";
inline constexpr const char* kDirection = "direction";
inline constexpr const char* kCheck = "check";
inline constexpr const char* kRequires = "requires";
inline constexpr const char* kArrives = "arrives";
inline constexpr const char* kRest = "rest";
inline constexpr const char* kFee = "fee";
inline constexpr const char* kOdds = "odds";
inline constexpr const char* kOutOf = "out_of";
inline constexpr const char* kArriveOdds = "arrive_odds";
inline constexpr const char* kArriveOutOf = "arrive_out_of";
inline constexpr const char* kAfter = "after";
///@}

inline constexpr int64_t kNewCapacity = 20;

/// The values of a call method, in the order they are shown.
const std::vector<std::string>& method_rows();

/// What one of a list's entries is called in messages.
std::string noun(const std::string& kind);

std::vector<const json::Object*> all(const json::Object& data, const std::string& kind);
std::vector<std::string> names(const BattleProject& project, const std::string& kind);

/// An entry; throws DocumentError without one.
const json::Object& entry(const BattleProject& project, const std::string& kind, const std::string& name);

/// How many entries every console can hold.
int most(const std::string& kind);

ContactRow list_row(const BattleProject& project, const std::string& name);

/// A method's values by method_rows(): texts, whether it arrives, and the numbers of the odds.
OrderedMap<json::Value> method_row(const BattleProject& project, const std::string& name);
std::vector<CallChangeRow> changes(const BattleProject& project, const std::string& name);

/// The script an event runs, or nothing.
std::string script_of(const BattleProject& project, const std::string& event);

/// A free name for a new entry.
std::string new_name(const BattleProject& project, const std::string& kind);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void add_list(const BattleProject& project, const std::string& name, const json::Value& capacity = kNewCapacity);

/// @param list  the contact list it uses; nothing for the first
void add_method(const BattleProject& project, const std::string& name, const std::optional<std::string>& list = {});
void remove(const BattleProject& project, const std::string& kind, const std::string& name);

/// @return the places of the scripts that now say the new name
std::vector<std::string> rename(BattleProject& project, const std::string& kind, const std::string& old,
                                const std::string& name);
void move(const BattleProject& project, const std::string& kind, const std::string& name, int by);
void set_list(const BattleProject& project, const std::string& name, const std::string& key,
              const json::Value& value);
void set_method(const BattleProject& project, const std::string& name, const std::string& key,
                const json::Value& value);
void add_change(const BattleProject& project, const std::string& name, const std::string& moment,
                const std::string& role, const std::string& value);

/// @param index  its place among changes()
void set_change(const BattleProject& project, const std::string& name, int index, const std::string& value);
void remove_change(const BattleProject& project, const std::string& name, int index);

/// @param script  nothing takes the event's script away
void set_script(const BattleProject& project, const std::string& event, const std::optional<std::string>& script);
///@}

/// The expressions of the lists and methods.
std::vector<WordHolder> expressions(const LiveData& data);

/// @name Names of other data, followed into the calls
/// Each gives the places that use the name, and renames them for a new one.
///@{
std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_step_effect(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_script(const LiveData& data, const std::string& old, const NewName& name);
///@}

} // namespace calls
} // namespace jasper::battle_edits
