/// @file
/// Reads the combination methods, before the creatures they are about are known.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/battle_messages.h"
#include "compilers/battles/combine_info.h"

namespace jasper::battles::method_records
{

using SlotRoles = std::vector<std::pair<std::string, std::optional<int>>>;

/// @return the names a slot can't have
const std::vector<std::string>& reserved_roles();

std::vector<MethodRecord> read(const json::Value& value, int most_inputs, const std::string& where);

/// @return each slot's place among the creatures; nothing for an item
std::vector<std::optional<int>> places_of(const std::vector<json::Object>& slots);

/// @return what the methods' own messages can name
MessageArguments message_arguments(const std::vector<MethodRecord>& methods);

/// @return the fewest creatures a combination can have
int fewest_creatures(const std::vector<MethodRecord>& methods);

/// @param items  whether to give the slots of items, not those of creatures
/// @return the slots' names with their places; nothing for a name with different places
SlotRoles slot_roles(const std::vector<MethodRecord>& methods, bool items);

/// The same with the method's name before each.
SlotRoles qualified_roles(const std::vector<MethodRecord>& methods, bool items);

/// @return every expression in the methods as the structure gives them
std::vector<std::string> expression_texts(const json::Value& value);

/// @return the entries of a list, or none when it isn't one
json::Array rows(const json::Value& value);

/// Adds a value to a list when it is a text.
void add_text(std::vector<std::string>& texts, const json::Value& value);

} // namespace jasper::battles::method_records
