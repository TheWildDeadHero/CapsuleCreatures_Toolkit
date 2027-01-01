/// @file
/// Checks the formats of a battle and the course of a turn.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/checks.h"

namespace jasper::battles
{

/// A place on the screen.
struct ScreenPoint
{
   int x;
   int y;
};

/// A format: who stands where.
struct FormatInfo
{
   Codes name;
   int positions;
   int sides;
   std::vector<int> side_of;             ///< The side of each position.
   std::vector<int> reach;               ///< The positions each one reaches, a bit each.
   std::vector<ScreenPoint> layout;      ///< Where each position is.
   std::vector<ScreenPoint> stands;      ///< Where each side's presenters are.
   int party_max;
   int on_target_fainted;                ///< The number of what happens to a move whose target is gone.
};

/// A phase at the end of a turn.
struct EndPhase
{
   int phase;
   int each;                             ///< The number of for whom its damage runs.
   std::vector<int> sources;             ///< The numbers of the sources of a phase of battlers.
};

/// The course of a turn.
struct TurnInfo
{
   /// @name Brackets
   ///@{
   int run = 0;
   int switching = 0;
   int item = 0;
   std::optional<int> move = {};         ///< Nothing: each move has its own.
   ///@}

   /// @name Numbers of rules
   ///@{
   int tie = 0;
   int send_order = 0;
   int start_hooks = 0;
   ///@}

   std::vector<int> effect_order = {};   ///< The sources' numbers, in the order their handlers run.
   std::vector<EndPhase> end = {};

   bool ends_with(const std::string& phase) const;
};

namespace turn_compiler
{

inline constexpr int kMaxPositions = 6;
inline constexpr int kMaxSides = 4;
inline constexpr int kMinSides = 2;
inline constexpr int kMaxParties = 6;
inline constexpr int kMaxBattlers = 24;
inline constexpr int kMaxEscapeAttempts = 255;
inline constexpr int kMaxEndPhases = 8;
inline constexpr int kMinBracket = -64;
inline constexpr int kMaxBracket = 63;

/// The bracket of moves that each have their own.
inline constexpr const char* kMovePriority = "priority";

/// @name Names, by number
///@{
const std::vector<std::string>& format_ranges();
const std::vector<std::string>& on_target_fainted();
const std::vector<std::string>& sources();
const std::vector<std::string>& end_phases();
const std::vector<std::string>& once_phases();
const std::vector<std::string>& phase_each();
const std::vector<std::string>& each_phases();
const std::vector<std::string>& tie_rules();
const std::vector<std::string>& send_orders();
const std::vector<std::string>& switch_in_orders();
///@}

/// The turn of a structure that says nothing about it.
const json::Object& default_turn();

std::vector<FormatInfo> compile_formats(const json::Array& entries, const std::string& where,
                                        const BattleTexts& texts, int party_size);

TurnInfo compile_turn(const json::Value& value, const std::string& where);

/// An object with another one's keys over it.
json::Object merged(const json::Object& usual, const json::Object& given);

/// The course of a turn as the lines inside the battle's rules.
std::vector<std::string> write(const TurnInfo& turn);

} // namespace turn_compiler

} // namespace jasper::battles
