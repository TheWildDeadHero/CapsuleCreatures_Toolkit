/// @file
/// What a game's plugins add to the editor, as plugin_host.py tells it.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// A window a plugin adds.
struct PluginWindow
{
   std::string plugin;
   std::string id;                       ///< Its name in the program.
   std::string title;
   std::string needs;                    ///< What it opens: "world", "game", "file" or "nothing".
   std::vector<std::string> suffixes;    ///< The endings of the files it opens.
   std::vector<std::string> hosts;       ///< The pages it is on, as the Python editor names them.
};

/// Something of a plugin that fills the bestiary from a file.
struct BestiaryImporter
{
   std::string plugin;
   std::string id;
   std::string title;
   std::string description;              ///< What it reads.
   std::vector<std::string> endings;     ///< The endings of the files it reads; none for any.
};

/// How a command's argument is written.
enum class ArgumentKind
{
   Text,       ///< One value.
   List,       ///< Any number of values.
   Repeated,   ///< The flag again before each value.
   Switch,     ///< A flag alone.
};

/// An argument of a plugin's command.
struct CommandArgument
{
   std::string name;
   std::optional<std::string> flag;      ///< The flag before its value, or nothing for a value that has its place.
   std::string help;
   ArgumentKind kind;
   std::vector<std::string> choices;     ///< The values it can have, or none for any.
   bool is_required;
   std::optional<std::string> usual;     ///< What it is when it is left out.
};

/// A command a plugin adds.
struct PluginCommand
{
   std::string plugin;
   std::string group;
   std::string name;
   std::string help;
   std::vector<CommandArgument> arguments;
};

/// A file format of a plugin's data.
struct PluginFormat
{
   std::string plugin;
   std::string id;
   std::string title;
   std::string suffix;
   bool can_export;
   bool can_import;
};

/// A text a plugin shows for a record.
struct PluginPreview
{
   std::string plugin;
   std::string id;
   std::string title;
   std::vector<std::string> points;
};

/// Something a plugin adds to one of the Python editor's windows.
struct PluginExtra
{
   /// The kind of a tab on the bestiary's page.
   static constexpr const char* kBestiaryTab = "bestiary_tab";

   std::string plugin;
   std::string kind;
   std::string title;
};

struct Contributions
{
   using Pair = std::pair<std::string, std::string>;

   /// Reads the answer to "contributions".
   static Contributions of(const json::Value& answer);

   bool follows_renames = false;      ///< Whether a plugin's code follows renames in the battle data.
   bool checks_worlds = false;        ///< Whether a plugin's code checks worlds.
   bool checks_bestiaries = false;    ///< Whether a plugin's code checks bestiaries.
   std::vector<std::string> loaded;   ///< The ids of the plugins that loaded.
   std::vector<Pair> errors;          ///< The folders of the plugins that did not, and why.
   std::vector<PluginWindow> windows;
   std::vector<PluginCommand> commands;
   std::vector<PluginFormat> formats;
   std::vector<PluginPreview> previews;
   std::vector<Pair> templates;       ///< Templates of battle data: the plugin and the folder.
   std::vector<BestiaryImporter> importers;
   std::vector<PluginExtra> extras;   ///< What needs a window of the Python editor.
};

} // namespace jasper
