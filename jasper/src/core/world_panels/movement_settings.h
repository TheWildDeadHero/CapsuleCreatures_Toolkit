/// @file
/// The settings a movement takes: a control each, and the settings they stand for.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "json/value.h"
#include "panels/node.h"

namespace jasper::movement_settings
{

/// The settings a movement starts with: a circuit doesn't compile without its legs. Null: none.
json::Value initial(const std::string& movement);

/// The controls for the settings the movement of an object or page takes.
/// @param vehicles  the world's movement modes
/// @param set       gets all of them, or null when all are the default
std::vector<Node> view(const json::Object& object, const std::vector<std::string>& vehicles,
                       std::function<void(const json::Value&)> set);

} // namespace jasper::movement_settings
