/// @file
/// The neutral battle that new battle data starts as: the editor's "blank" template.
#pragma once

#include "json/value.h"

namespace jasper::battle_edits::blank_battle
{

json::Object battle();
json::Object structure();
json::Object ruleset();

} // namespace jasper::battle_edits::blank_battle
