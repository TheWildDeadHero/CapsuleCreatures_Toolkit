/// @file
/// Writes a compiled battle as the C++ sources the engine's tools/battle_compiler.py makes of it.
#pragma once

#include <string>

namespace jasper::battles
{

struct BattleInfo;

namespace battle_writer
{

/// @return the source with the battle's data and rules
std::string write(const BattleInfo& battle);

/// @return the header with the numbers of everything that has a name; throws ManifestError when two names give the
///         same identifier
std::string write_ids(const BattleInfo& battle);

} // namespace battle_writer

} // namespace jasper::battles
