/// @file
/// Compiles a map manifest (capsule.map/2) against its tilesets: tiles without repeats, palette banks, chunks and the
/// border. It refuses what the engine's map compiler refuses.
#pragma once

#include <map>
#include <memory>
#include <string>
#include <vector>

#include "compilers/compiled_map.h"
#include "compilers/tileset.h"
#include "compilers/world_rules.h"
#include "json/value.h"

namespace jasper::map_compiler
{

/// The compiled tilesets a map may use, by name.
using Tilesets = std::map<std::string, std::shared_ptr<const Tileset>>;

/// Compiles a map; throws ManifestError when the manifest breaks a rule.
/// @param name      its name in the world
/// @param source    the manifest
/// @param tilesets  the tilesets it may use
/// @param rules     what the world says about its maps
CompiledMap compile(const std::string& name, const json::Object& source, const Tilesets& tilesets,
                    const WorldRules& rules);

} // namespace jasper::map_compiler
