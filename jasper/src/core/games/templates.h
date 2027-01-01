/// @file
/// Battle data templates: folders with a template.json that names the files of each part. New games start from one.
///
/// They come from the program itself, the engine's sample games, the reference rules and plugins, in this order; an id
/// found again is left out.
#pragma once

#include <array>
#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// The folders with what the program needs besides itself. An empty path: it is not there.
struct ProgramFiles
{
   std::filesystem::path engine = {};      ///< The engine that comes with the program.
   std::filesystem::path templates = {};   ///< Its own battle data templates.
   std::filesystem::path scene = {};       ///< The template files of a new game's first scene.

   /// The folders inside the program's folder of data.
   static ProgramFiles in(const std::filesystem::path& folder);
};

namespace templates
{

/// @name Keys and names in games
///@{
inline constexpr const char* kSchema = "schema";
inline constexpr const char* kEditor = "editor";   ///< The studio's own notes in a manifest.
inline constexpr const char* kProjectFile = "reference/project.json";
///@}

/// The parts a template may give, in the order they are copied and listed.
inline constexpr std::array<const char*, 3> kParts = {"structure", "logic", "content"};

enum class Origin
{
   Program,
   Engine,
   Reference,
   Plugin,
};

struct Template
{
   std::string id;
   std::string name;
   std::string description;
   int64_t version;
   std::filesystem::path folder;
   Origin origin;

   /// The files of each part it gives, from its folder, in the order of kParts.
   std::vector<std::pair<std::string, std::vector<std::string>>> parts;

   std::string plugin = {};   ///< The plugin it comes from, if one.

   /// The template as lists show it.
   std::string label() const;

   /// Where it was found, in words.
   std::string origin_text() const;

   /// The files of some parts, in the order of kParts (no parts named: all). Refuses a part it does not give.
   std::vector<std::string> files(const std::optional<std::vector<std::string>>& wanted = std::nullopt) const;
};

/// Reads a template from its folder or its template.json.
Template load(const std::filesystem::path& path, Origin origin, const std::string& plugin = "");

/// Templates that were found, and what kept others out.
struct Found
{
   std::vector<Template> templates;
   std::vector<std::string> problems;
};

/// Every template.
/// @param engine   the engine in use (empty: none, which is a problem to report)
/// @param plugins  the templates plugins add: the plugin and the template's path
Found discover(const ProgramFiles& program, const std::filesystem::path& engine,
               const std::vector<std::pair<std::string, std::filesystem::path>>& plugins = {});

/// The folder of the reference rules with their templates, or nothing: the one the environment variable
/// CAPSULE_REFERENCE names, else the copy of their repository beside a folder the program is in.
std::optional<std::filesystem::path> reference_folder(const std::filesystem::path& program);

/// The path of a file a template names: a plain relative one inside its folder. Refuses others.
std::string plain_relative(const json::Value& value, const std::string& where);

/// Copies the files of a template's parts into a folder, and notes the template in the manifests among them. Refuses
/// to replace a file.
/// @return the files written
std::vector<std::filesystem::path> apply(const Template& from, const std::filesystem::path& folder,
                                         const std::optional<std::vector<std::string>>& parts = std::nullopt);

/// The template a manifest was copied from, or nothing.
std::optional<json::Object> recorded(const std::filesystem::path& manifest);

/// The battle and asset manifests among some files, by the key a project manifest names them with.
std::map<std::string, std::filesystem::path> game_manifests(const std::vector<std::filesystem::path>& files);

/// Makes a game in a new or empty folder: the template's files in data/, its project manifest, a first scene and a
/// world with a tileset and a map.
/// @param name    the game's name (empty: the folder's)
/// @param engine  the engine in use (empty: none)
/// @return its project manifest
std::filesystem::path new_game(const std::filesystem::path& folder, const Template& from, const std::string& name,
                               const ProgramFiles& program, const std::filesystem::path& engine);

} // namespace templates

} // namespace jasper
