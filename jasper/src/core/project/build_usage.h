/// @file
/// What the last build of a game says it uses of the engine, and the game's exclusion manifest: the engine modules,
/// script operations and effect items the next build leaves out. The engine's own copy of these rules is
/// tools/usage_exclude.py; both must agree.
#pragma once

#include <array>
#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "errors.h"
#include "json/value.h"

namespace jasper
{

/// A build folder, a report or a manifest that cannot be read or written.
class UsageError : public StudioError
{
public:
   using StudioError::StudioError;
};

/// What a build folder says about one game.
struct BuildUsage
{
   /// Something the last check of the game's manifest found.
   struct Finding
   {
      std::string level;   ///< "error", "warning" or "note".
      std::string text;
   };

   std::string game;
   json::Object report;                       ///< What the game's data uses.
   std::optional<json::Object> suggestion;    ///< What the build says can be left out, if it wrote that.
   std::vector<Finding> findings;
   std::filesystem::path listing;             ///< The listing of the GBA program's symbols (empty: none).
   std::map<std::string, int64_t> linked;     ///< The bytes each module links, by that listing.
};

/// An engine module.
struct ModuleUsage
{
   std::string name;
   std::vector<std::string> used_by;     ///< The kinds of data that use it.
   bool is_excludable;                   ///< Whether a game can leave it out at all.
   bool is_suggested;                    ///< Whether the build says this game can.
   bool is_called;                       ///< Whether the game's own code must be what uses it.
   bool is_excluded;
   std::optional<int64_t> gba_bytes;     ///< Nothing without a listing.
};

/// A script operation, or something the effect programs of battles can use.
struct ItemUsage
{
   std::string list;   ///< The manifest's list it belongs to.
   std::string name;
   int64_t uses;
   bool is_suggested;
   bool is_excluded;

   /// Whether nearly every effect program needs it: only a game without effect logic leaves it out.
   bool is_core = false;
};

namespace build_usage
{

/// @name The lists of an exclusion manifest
///@{
inline constexpr const char* kModules = "modules";
inline constexpr const char* kScriptOps = "script_ops";

/// A list of effect items a game can leave out.
struct EffectList
{
   const char* key;
   const char* word;       ///< What one of its items is.
   const char* category;   ///< What the usage report counts them under.
   const char* type;       ///< The enum of the engine's effect machine that lists the items.
   bool is_lower_case;     ///< Whether the items are written in lower case with underscores.

   /// Its items, in the engine's order; none when the engine's header cannot be read.
   std::vector<std::string> names(const std::filesystem::path& engine) const;
};

inline constexpr std::array<EffectList, 3> kEffectLists = {{
   {"effect_ops", "op", "effect.op", "Op", false},
   {"effect_refs", "read", "effect.ref", "Ref", true},
   {"effect_hooks", "hook", "effect.hook", "Hook", true},
}};

/// What an effect item is: an op, a read or a hook.
std::string kind_of(const ItemUsage& item);
///@}

/// Lets a game leave out no effect items any more: a new game's own logic may need any of them. Throws a StudioError
/// when the manifest it names cannot be read.
/// @param project  the game's project manifest
/// @param game     the folder its entries count from
void keep_effect_items(const std::filesystem::path& project, const std::filesystem::path& game);

/// The manifest that is made for a game that names none.
inline constexpr const char* kStandardManifest = "reference/exclude.json";

/// Chosen names, by list.
using Chosen = std::map<std::string, std::vector<std::string>>;

/// The name the build files a project's reports under. Throws UsageError when it has none.
std::string game_name(const Document& project);

/// Reads what a build folder says about a game. Throws a StudioError when it has no report of it.
/// @param engine  the engine's folder
BuildUsage read(const std::filesystem::path& build, const std::string& game, const std::filesystem::path& engine);

/// The file the project names as its exclusion manifest, or nothing.
std::optional<std::filesystem::path> manifest_file(const Document& project);

/// The game's exclusion manifest, or nothing when there is none yet.
std::optional<json::Object> read_manifest(const Document& project);

/// The names a manifest's list holds.
std::vector<std::string> names(const std::optional<json::Object>& manifest, const std::string& list);

/// @name What a build says, item by item
///@{
std::vector<ModuleUsage> modules(const BuildUsage& usage, const std::optional<json::Object>& manifest);

/// @param engine  the engine's folder, whose script machine names the operations
std::vector<ItemUsage> script_operations(const BuildUsage& usage, const std::optional<json::Object>& manifest,
                                         const std::filesystem::path& engine);
std::vector<ItemUsage> effect_items(const BuildUsage& usage, const std::optional<json::Object>& manifest,
                                    const std::filesystem::path& engine);
///@}

/// A manifest of chosen items. Each keeps the reason the build or the old manifest gives.
json::Object make_manifest(const BuildUsage& usage, const Chosen& chosen, const std::optional<json::Object>& old);

/// Where a manifest was written, and whether the project names it only since then.
struct Saved
{
   std::filesystem::path file;
   bool is_new;
};

/// Writes the game's manifest. A project that names none names the standard one then, as one undo step.
Saved save(Document& project, const json::Object& manifest);

} // namespace build_usage

} // namespace jasper
