/// @file
/// What a creature's record gives to the battle's conditions and formulas, and what becomes of it when it grows.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "compilers/battles/battle_info.h"
#include "json/value.h"

namespace jasper::battle_edits
{

/// What happens to a creature at a trigger.
struct GrowthChange
{
   static constexpr const char* kBlocked = "blocked";
   static constexpr const char* kSpecies = "species";
   static constexpr const char* kForm = "form";

   std::string kind;                          ///< One of those.
   std::string name = {};
   int form = 0;
   std::optional<std::string> also = {};      ///< A creature that joins the party.
   bool takes_item = false;

   /// A change, or that nothing happens, for people.
   static std::string text_of(const std::optional<GrowthChange>& change);
};

namespace growth_values
{

using battles::BattleInfo;

/// The values of flags and variables of the game, by "kind.name".
using GameValues = std::map<std::string, int64_t>;

/// What the conditions are asked with.
struct Moment
{
   std::string trigger;
   std::optional<std::string> item = {};
   json::Object context = {};               ///< The values the game gives.
   GameValues game = {};
};

/// The number of a record's species; throws DocumentError.
int species_of(const BattleInfo& battle, const json::Object& record);
int form_of(const BattleInfo& battle, const json::Object& record);

/// The roles that are computed from the others.
json::Object derived(const BattleInfo& battle, const json::Object& record);

/// A record with its computed roles made again, but for some.
json::Object derived_again(const BattleInfo& battle, const json::Object& record, const std::set<std::string>& kept);

std::vector<int64_t> stats(const BattleInfo& battle, const json::Object& record);

/// What a stat's formula gets.
struct StatParts
{
   int64_t base;
   int64_t gene = 0;
   int64_t training = 0;
   int64_t awaken = 0;
   int64_t level = 1;
   int64_t percent = battles::kPercent;      ///< Of the trait.
};

int64_t stat_of(const BattleInfo& battle, int stat, const StatParts& parts);

/// What makes the stats of a creature; an empty list is all zeros.
struct StatSource
{
   std::string species;
   int64_t level = 1;
   std::vector<int64_t> genes = {};
   std::vector<int64_t> training = {};
   std::optional<std::string> trait = {};
   std::vector<int64_t> awaken = {};
};

std::vector<int64_t> stats_of(const BattleInfo& battle, const StatSource& source);

/// The values of the names of a scope for a record.
Values of(const BattleInfo& battle, const battles::WhenScope& scope, const json::Object& record,
          const Moment& moment);

/// The same for the scope of growth.
Values of(const BattleInfo& battle, const json::Object& record, const Moment& moment);
bool holds(const BattleInfo& battle, int rule, const Values& values);
std::optional<GrowthChange> change_of(const BattleInfo& battle, const json::Object& record, const Moment& moment);

/// The training of each stat after a foe is beaten.
std::vector<int64_t> trained(const BattleInfo& battle, std::vector<int64_t> training, const std::string& foe,
                             int64_t level);

int64_t derive(const battles::GenerationEntry& entry, const Values& values, int element);

/// What a record gives to the formulas of computed roles.
Values inputs(const BattleInfo& battle, const json::Object& record);
int64_t context_value(const battles::ContextValue& value, const json::Object& context);

/// A value's number, 0 without one.
int64_t number(const json::Value& value);

} // namespace growth_values
} // namespace jasper::battle_edits
