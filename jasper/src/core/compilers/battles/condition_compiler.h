/// @file
/// Checks move flags, statuses and weathers.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/condition_info.h"
#include "compilers/battles/name_index.h"

namespace jasper::battles::condition_compiler
{

inline constexpr int kMaxMoveFlags = 16;

/// The text of a lost turn.
inline constexpr const char* kSkip = "skip";

/// The moments statuses and weathers have texts for.
const std::vector<std::string>& status_texts();
const std::vector<std::string>& weather_texts();

/// Checks the names of the moves' flags; throws ManifestError, as all of these do.
std::vector<std::string> compile_move_flags(const json::Object& battle, const std::string& where);

std::vector<StatusInfo> compile_statuses(const json::Array& entries, const NameIndex& types, const std::string& where,
                                         const BattleTexts& texts, const std::vector<std::string>& move_flags);

std::vector<WeatherInfo> compile_weathers(const json::Array& entries, const NameIndex& types,
                                          const std::string& where, const BattleTexts& texts);

} // namespace jasper::battles::condition_compiler
