/// @file
/// The ways creatures are combined: what goes in, what is asked and where the result goes.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/named_list.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battles/combine_info.h"

namespace jasper::battle_edits
{

/// A combination method as it is listed.
struct MethodRow
{
   int index;
   std::string name;
   std::string label;
   std::string kind;
   int64_t min;
   int64_t max;
   std::vector<std::string> roles;
   std::string delivery;
   std::string afterwards;
   std::string held_items;
   int rules;
   std::vector<std::string> tables;
   std::vector<std::string> users;
};

namespace combination
{

inline constexpr const char* kKind = "kind";
inline constexpr const char* kDelivery = "delivery";
inline constexpr const char* kEggs = "allow_eggs";
inline constexpr const char* kLevel = "level";
inline constexpr const char* kOdds = "odds";
inline constexpr const char* kFee = "fee";
inline constexpr const char* kRequires = "requires";
inline constexpr int kFewestInputs = 1;
inline constexpr int kLongestLabel = 16;
inline constexpr int kUsualCount = 2;

const NamedList& list();
int most_inputs();

/// What can become of what is in a slot.
std::vector<std::string> slot_afterwards(bool is_item);

/// The methods of some battle data, also those that don't compile.
std::vector<battles::MethodRecord> records(const json::Object& data);

/// The fewest and most inputs of a method.
std::pair<int64_t, int64_t> count_of(const json::Object& method);

/// Whether the player can choose among results, and who chooses.
bool offers_results(const json::Object& method);
std::string chooser_of(const json::Object& method);
std::vector<MethodRow> rows(const BattleProject& project);

/// The lines of the scripts that use a method.
std::vector<std::string> script_users(const BattleProject& project, const std::string& name);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile. An empty text is the usual value.
///@{
void add(const BattleProject& project, const std::string& name, int count = kUsualCount,
         std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& name);

/// @return the changed places
std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name);
void set_kind(const BattleProject& project, const std::string& name, const std::string& kind);
void set_delivery(const BattleProject& project, const std::string& name, const std::string& delivery);
void set_afterwards(const BattleProject& project, const std::string& name, const std::string& after);
void set_held_items(const BattleProject& project, const std::string& name, const std::string& where);
void set_result_chooser(const BattleProject& project, const std::string& name, const std::string& who);
void set_flag(const BattleProject& project, const std::string& name, const std::string& key, bool on);
void set_level(const BattleProject& project, const std::string& name, const std::string& expression);

/// @param key  kOdds or kFee
void set_value(const BattleProject& project, const std::string& name, const std::string& key,
               const std::string& expression);
void set_count(const BattleProject& project, const std::string& name, int64_t low, int64_t high);
///@}

/// @name Changes of a slot, by its place
///@{
void set_slot_item(const BattleProject& project, const std::string& name, int slot, const std::string& items);
void set_slot_quantity(const BattleProject& project, const std::string& name, int slot, const std::string& quantity);
void set_slot_afterwards(const BattleProject& project, const std::string& name, int slot,
                         const std::optional<std::string>& after);
void set_slot_requires(const BattleProject& project, const std::string& name, int slot, const std::string& text);
std::vector<std::string> rename_slot(BattleProject& project, const std::string& name, int slot,
                                     const std::string& role);
///@}

void set_message(const BattleProject& project, const std::string& name, const std::string& moment,
                 const std::optional<std::string>& key);

/// The places that say a message, renamed when a new name is given.
std::vector<std::string> message_uses(const BattleProject& project, const std::string& key,
                                      const NewName& name = std::nullopt);

/// What the methods' messages can say besides the usual.
battles::MessageArguments message_arguments(const BattleProject& project);

} // namespace combination
} // namespace jasper::battle_edits
