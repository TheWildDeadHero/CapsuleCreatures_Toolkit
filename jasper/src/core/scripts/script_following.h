/// @file
/// Renames in a game's scripts that follow a rename in other data, such as a contact list's.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "documents/workspace.h"

namespace jasper
{

/// A place of a game's scripts that says "WORD KIND NAME", where NAME belongs to other data.
struct StatementName
{
   std::string word;                       ///< The statement's word.
   std::vector<std::string> kinds;         ///< The kinds that take such a name.
   std::optional<std::string> mark = {};   ///< A word the name stands after, or nothing when it follows the kind.
};

/// A rename: from, to.
using Renamed = std::pair<std::string, std::string>;

/// What a rename in other data changed in the scripts.
struct ScriptFollowing
{
   std::vector<std::string> places;                      ///< The sources, each with its number of changed lines.
   std::vector<std::shared_ptr<Document>> documents;     ///< Their documents.
};

namespace script_following
{

inline constexpr const char* kSourceSchema = "capsule.script-source/1";

/// Renames what other data named in the scripts. A manifest that can't be read has nothing to rename; throws
/// DocumentError for a source with a syntax error.
/// @param manifest     the scripts manifest
/// @param keywords     words of the language that name nothing
/// @param where        the statements that use the name
/// @param identifiers  flags, variables and scripts made from the name, renamed with it
ScriptFollowing follow(const std::filesystem::path& manifest, Workspace& workspace,
                       const std::set<std::string>& keywords, const StatementName& where, const Renamed& name,
                       const std::vector<Renamed>& identifiers = {});

} // namespace script_following
} // namespace jasper
