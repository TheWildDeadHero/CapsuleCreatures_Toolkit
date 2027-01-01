/// @file
/// Writes the logic that comes with a condition's settings, in the effect language.
#pragma once

#include <string>

#include "compilers/battles/condition_info.h"

namespace jasper::battles::condition_logic
{

/// @name The logic of a condition; nothing when its settings ask for none
///@{
std::string of(const StatusInfo& status);
std::string of(const WeatherInfo& weather);
std::string of(const VolatileInfo& one);

/// The logic that says the texts of a side's or the field's condition.
std::string of_texts(const std::string& kind, const ConditionInfo& one);
///@}

/// A name as the effect language writes it.
std::string quoted(const std::string& name);

} // namespace jasper::battles::condition_logic
