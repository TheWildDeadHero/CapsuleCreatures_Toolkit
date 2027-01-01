/// @file
/// Compiles the conditions over a creature, and finds on which triggers they can hold.
#pragma once

#include <memory>
#include <string>
#include <vector>

#include "compilers/battles/growth_info.h"
#include "json/value.h"

namespace jasper::battles::when_rules
{

/// @return the triggers an item goes with
const std::vector<std::string>& item_triggers();

/// @param text   the condition
/// @param on     the triggers it is asked on, or null for all
/// @param owner  what it is for, for the messages
GrowthRule compile(const json::Value& text, const json::Value& on, const std::shared_ptr<const WhenScope>& scope,
                   const std::string& where, const std::string& owner);

} // namespace jasper::battles::when_rules
