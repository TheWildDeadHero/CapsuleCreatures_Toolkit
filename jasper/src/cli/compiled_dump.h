/// @file
/// A compiled map as JSON, with the names the engine's map compiler uses, to compare the two.
#pragma once

#include "compilers/compiled_map.h"
#include "json/value.h"

namespace jasper::compiled_dump
{

/// Dumps a map.
/// @param map       the compiled map
/// @param resolved  the manifest it was compiled from
json::Object of(const CompiledMap& map, const json::Object& resolved);

} // namespace jasper::compiled_dump
