/// @file
/// The plugins a game lists, and the plugin.json of each.
#pragma once

#include <cstdint>
#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

/// A plugin's plugin.json.
struct PluginManifest
{
   static constexpr const char* kFile = "plugin.json";

   std::filesystem::path folder;             ///< The plugin's folder.
   std::string id;
   std::string version;
   int64_t api = 0;                          ///< The number of the plugin interface it is written for.
   std::optional<std::string> studio;        ///< The Studio releases it needs, or nothing for any.
   std::vector<std::string> plugins;         ///< The plugins it needs.
   std::optional<std::string> extension;     ///< The Python module with what it adds to the editor, or nothing.
   std::optional<std::string> connector;     ///< The Python module with its connector, or nothing.
   std::string title;                        ///< Its name for the user.

   /// Reads a plugin's manifest; throws DocumentError when it cannot be read or breaks a rule.
   static PluginManifest read(const std::filesystem::path& folder);
};

/// A plugin a game lists.
struct GamePlugin
{
   std::filesystem::path folder;
   std::optional<PluginManifest> manifest;   ///< Nothing when it cannot be read.
   std::optional<std::string> problem;       ///< Why it is not used, or nothing.

   /// The plugins a game lists, in their order; throws DocumentError when the list is damaged.
   /// @param project  the game's project manifest
   static std::vector<GamePlugin> all(const Document& project);

   /// Their folders.
   static std::vector<std::filesystem::path> folders(const Document& project);
};

} // namespace jasper
