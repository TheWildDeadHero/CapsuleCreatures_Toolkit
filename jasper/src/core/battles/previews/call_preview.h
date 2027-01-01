/// @file
/// What a call does, as the engine does it: whether it can be made, its odds, its fee and what it changes.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battles/previews/growth_values.h"

namespace jasper::battle_edits
{

struct CallOutcome
{
   bool holds;                                   ///< Whether the call's condition holds.
   std::optional<int64_t> odds;                  ///< That it is answered; nothing is always.
   int out_of;
   int64_t fee;
   std::optional<int64_t> after;                 ///< The steps until the creature arrives, if it comes.
   std::optional<int64_t> arrive_odds;           ///< Nothing is always.
   int arrive_out_of;
   int64_t rest;                                 ///< The steps until the next call.

   /// The roles that change, by the moment.
   std::vector<std::pair<std::string, std::vector<std::pair<std::string, int64_t>>>> changes;
};

namespace call_preview
{

/// The creatures of a call.
struct Creatures
{
   json::Object callee;
   std::optional<json::Object> caller = {};
};

/// What a call does; throws ManifestError.
/// @param parts  the contact's numbers: calls, contacts, alike, coming
CallOutcome of(const battles::BattleInfo& battle, const std::string& name, const Creatures& creatures,
               const Values& parts);

/// An outcome in a line.
std::string text_of(const CallOutcome& outcome);

} // namespace call_preview

} // namespace jasper::battle_edits
