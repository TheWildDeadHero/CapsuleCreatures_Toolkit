/// @file
/// The words of test battle scenarios.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::battle_edits::scenario_words
{

/// @name Keys of a scenario
///@{
inline constexpr const char* kFormat = "format";
inline constexpr const char* kSeed = "seed";
inline constexpr const char* kNoEscape = "no_escape";
inline constexpr const char* kOwnerTexts = "owner_texts";
inline constexpr const char* kField = "field";
inline constexpr const char* kWeather = "weather";
inline constexpr const char* kWeatherTurns = "weather_turns";
inline constexpr const char* kParties = "parties";
inline constexpr const char* kMembers = "members";
inline constexpr const char* kPartyData = "data";          ///< A party of the battle data, by name.
inline constexpr const char* kPokes = "pokes";
inline constexpr const char* kChoices = "choices";
inline constexpr const char* kAnswers = "answers";
inline constexpr const char* kStop = "stop";
inline constexpr const char* kTrace = "trace";
inline constexpr const char* kExpect = "expect";
inline constexpr const char* kGenerator = "rng";
///@}

/// @name Choices
///@{
inline constexpr const char* kFirstMove = "first";
inline constexpr const char* kRunAway = "run";
inline constexpr const char* kMove = "move";
inline constexpr const char* kSwitch = "switch";
inline constexpr const char* kTarget = "target";
inline constexpr const char* kItem = "item";
///@}

/// @name What holds when nothing is said
///@{
inline constexpr const char* kDefaultGenerator = "default";
inline constexpr int64_t kDefaultSeed = 1;
inline constexpr const char* kStopEnd = "end";
inline constexpr const char* kDefaultController = "ai";
///@}

inline constexpr const char* kPlayerController = "human";
inline constexpr const char* kEvents = "events";
inline constexpr const char* kUnowned = "unowned";
inline constexpr int kMaxParties = 6;

const std::vector<std::string>& traces();
const std::vector<std::string>& controllers();
const std::vector<std::string>& party_flags();
const std::vector<std::string>& answer_kinds();
const std::vector<std::string>& stop_kinds();

/// What a scenario asks to be traced.
std::vector<std::string> traces_of(const json::Object& scenario);

/// The generator a scenario runs with.
std::string generator_of(const json::Object& scenario);

/// The whole number a text holds, or null.
json::Value number(const std::string& text);

} // namespace jasper::battle_edits::scenario_words
