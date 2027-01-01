/// @file
/// Compiles a whole battle as the engine's tools/battle_compiler.py does.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_info.h"
#include "compilers/battles/logic_compiler.h"
#include "compilers/battles/name_index.h"
#include "compilers/manifest_sources.h"
#include "game_text/code_page.h"

namespace jasper::battles
{

class BattleSource;

struct BattleOptions
{
   ManifestSources sources = {};                            ///< Changes that are not saved yet.
   std::shared_ptr<const CodePage> page = {};               ///< The game's code page; never null.
   std::optional<std::string> platform = {};                ///< The console; nothing: none in particular.
   std::optional<std::filesystem::path> scripts = {};       ///< The scripts manifest, for its placeholders.
};

namespace battle_compiler
{

/// The lists of a battle with the most entries each has.
const std::vector<std::pair<std::string, int>>& limits();

/// Compiles a battle; throws ManifestError, also for data damaged beyond what the rules name.
/// @param files  gets every file that was read, also when it fails
std::shared_ptr<const BattleInfo> compile(const std::filesystem::path& path, const BattleOptions& options,
                                          std::vector<std::filesystem::path>* files = nullptr);

/// @return the codes of the placeholders a scripts manifest declares; throws ManifestError when one is the
///         battle's too
text_format::Arguments placeholders_of(const std::optional<std::filesystem::path>& scripts,
                                       const std::shared_ptr<const CodePage>& page, const std::string& where);

} // namespace battle_compiler

} // namespace jasper::battles
