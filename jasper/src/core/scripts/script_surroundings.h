/// @file
/// What a game's scripts are checked against: the engine's language and the rest of the game, as they are on the disk.
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "game_text/code_page.h"
#include "json/value.h"
#include "scripts/script_bank.h"
#include "scripts/script_battle.h"
#include "scripts/script_language.h"
#include "scripts/script_outline.h"
#include "scripts/script_world.h"

namespace jasper
{

/// What a check of a game's scripts found.
struct ScriptCheck
{
   std::vector<ScriptDiagnostic> diagnostics;   ///< In the order they were found.
   ScriptOutline outline;
   std::vector<std::string> override_sets;      ///< The override sets of the world's maps.
   std::string summary;                         ///< The scripts' size, or how many errors there are.
   std::optional<ScriptBank> bank;              ///< The compiled scripts, or nothing when they have errors.
};

class ScriptCompiler;

class ScriptSurroundings
{
public:
   /// Reads what a scripts manifest names; throws StudioError when the engine or the code page can't be read.
   /// @param path    the scripts manifest's file
   /// @param engine  the engine's folder
   ScriptSurroundings(const json::Object& manifest, const std::filesystem::path& path,
                      const std::filesystem::path& engine);

   const ScriptLanguage& language() const;

   /// The game's code page.
   const std::shared_ptr<const CodePage>& page() const;

   /// What scripts know of the creatures' record alone; throws ScriptError when its file can't be read or is wrong.
   ScriptBattle record(const json::Object& manifest) const;

   /// Compiles sources with the engine's rules; throws DocumentError when a manifest the scripts name can't be read.
   /// The result must not outlive this.
   std::unique_ptr<const ScriptCompiler> compile(const json::Object& manifest,
                                                 const ScriptOutline::Texts& sources) const;

   /// Checks sources with the engine's rules.
   ScriptCheck check(const json::Object& manifest, const ScriptOutline::Texts& sources) const;

private:
   std::filesystem::path folder_;
   ScriptLanguage language_;
   std::shared_ptr<const CodePage> page_;
   std::optional<std::map<uint32_t, std::string>> assets_;
   std::optional<ScriptWorld> world_;

   /// The bestiary the game's manifest names, or nothing.
   std::optional<std::filesystem::path> bestiary_;

   /// Why a manifest the scripts manifest names can't be read, or nothing.
   std::optional<std::string> problem_;
};

} // namespace jasper
