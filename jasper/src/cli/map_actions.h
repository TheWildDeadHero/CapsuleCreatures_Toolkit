/// @file
/// Runs the map editor's actions from JSON: {"action": NAME, ...}. Each one is what a click in the editor does, so a
/// script and a user get the same files.
#pragma once

#include "editing/map_session.h"
#include "json/value.h"

namespace jasper::map_actions
{

/// Runs one action.
void run(MapSession& session, const json::Object& action);

} // namespace jasper::map_actions
