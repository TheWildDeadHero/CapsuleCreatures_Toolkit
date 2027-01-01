/// @file
/// See plugins_panel.h.
#include "plugin_panels/plugins_panel.h"

#include <algorithm>

#include "collections.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kListWidth = 36;

/// What an extra is called: its kind and its title.
std::string name_of_extra(const PluginExtra& extra)
{
   return trimmed(message(replaced(extra.kind, "_", " "), " ", extra.title));
}

Node error(const std::string& text)
{
   return nodes::label(text, TextStyle::Error);
}

/// The entries of a list that a plugin gives.
template <typename T>
std::vector<T> of_plugin(const std::vector<T>& list, const std::string& plugin)
{
   return kept(list, [&](const T& entry) { return entry.plugin == plugin; });
}

} // namespace

PluginsPanel::PluginsPanel(Document& project, GamePlugins& plugins, std::function<void()> show_data) :
   ProjectPanel(project), plugins_(plugins), show_data_(std::move(show_data))
{
}

std::string PluginsPanel::name_of(const GamePlugin& plugin)
{
   return plugin.manifest ? plugin.manifest->title : plugin.folder.filename().string();
}

Node PluginsPanel::view()
{
   OpenPlugins& open = plugins_.open;

   if (!open.is_loaded())
   {
      open.load();
   }

   const std::vector<GamePlugin>& listed = open.plugins();
   auto chosen = std::ranges::find(listed, std::filesystem::path(folder_), &GamePlugin::folder);
   const GamePlugin* shown = chosen != listed.end() ? &*chosen : listed.empty() ? nullptr : &listed.front();
   std::vector<ListEntry> entries = mapped(listed, [&](const GamePlugin& plugin)
   {
      bool is_used = !open.problem_of(plugin);
      return ListEntry{.id = plugin.folder.string(), .text = name_of(plugin),
                       .detail = is_used ? plugin.manifest->version : "not loaded",
                       .style = is_used ? TextStyle::Normal : TextStyle::Error, .tip = plugin.folder.string()};
   });
   std::string selected = shown != nullptr ? shown->folder.string() : "";
   Node list = nodes::list(std::move(entries), selected, [this](const std::string& id)
   {
      folder_ = id;
      refresh();
   });
   return nodes::column({
      nodes::row({nodes::label(open.is_loaded() ? message(listed.size(), " plugin(s) in the project's list")
                                                : "Reading the plugins...").with({.fills = true}),
                  nodes::button("Reload", [this]
                  {
                     plugins_.checks.forget();
                     plugins_.open.reload();
                     plugins_.open.load();
                  }).with({.tip = "Read the plugins again (after their files changed)"})}),
      open.problem().empty() ? std::nullopt : std::optional(error(open.problem())),
      nodes::split(true, {list.with({.key = kList, .width = kListWidth}),
                          nodes::scroll(shown != nullptr ? details(*shown) : nodes::column(std::vector<Node>()))
                             .with({.key = selected, .fills = true})}).with({.fills = true}),
      plugins_.programs.log(),
   }).with({.fills = true});
}

Node PluginsPanel::details(const GamePlugin& plugin)
{
   std::optional<std::string> problem = plugins_.open.problem_of(plugin);

   if (!plugin.manifest)
   {
      return nodes::column({nodes::label(name_of(plugin), TextStyle::Heading), error(problem.value_or(""))});
   }

   const PluginManifest& manifest = *plugin.manifest;
   const Contributions& added = plugins_.open.added();
   std::vector<Node> windows = mapped(of_plugin(added.windows, manifest.id),
                                      [this](const PluginWindow& window) { return window_row(window); });
   std::vector<Node> commands = mapped(of_plugin(added.commands, manifest.id),
                                       [this](const PluginCommand& command) { return command_row(command); });
   std::vector<std::string> data = mapped(of_plugin(added.formats, manifest.id), &PluginFormat::title);
   append(data, mapped(of_plugin(added.previews, manifest.id), &PluginPreview::title));

   auto group_of = [](const char* title, std::vector<Node>& rows)
   {
      return rows.empty() ? std::nullopt : std::optional(nodes::group(title, nodes::column(std::move(rows))));
   };

   return nodes::column({
      nodes::label(manifest.title, TextStyle::Heading),
      nodes::label(message(manifest.id, ", version ", manifest.version, ", plugin API ", manifest.api),
                   TextStyle::Muted),
      nodes::label(plugin.folder.string(), TextStyle::Muted),
      problem ? std::optional(error(*problem)) : std::nullopt,
      manifest.connector ? std::optional(nodes::row({
         nodes::label("It puts data on the game's records.").with({.fills = true}),
         nodes::button("Plugin data", show_data_)})) : std::nullopt,
      data.empty() ? std::nullopt : std::optional(nodes::label("On the Plugin data tab: " + join(data, ", "))),
      group_of("Windows", windows),
      group_of("Commands", commands),
      extras_view(manifest.id),
   });
}

Node PluginsPanel::window_row(const PluginWindow& window)
{
   return nodes::row({
      nodes::button("Open " + window.title, [this, window] { plugins_.programs.open(window); })
         .with({.key = "open " + window.id, .tip = "The window runs in the Python editor, on the saved game"}),
      nodes::label(window.suffixes.empty() ? "" : "opens " + join(window.suffixes, ", "), TextStyle::Muted)
         .with({.fills = true}),
   });
}

Node PluginsPanel::command_row(const PluginCommand& command)
{
   return nodes::row({
      nodes::button(command.name + "...", [this, command] { plugins_.programs.run(command); })
         .with({.key = command.name}),
      nodes::label(command.help).with({.fills = true}),
   });
}

std::optional<Node> PluginsPanel::extras_view(const std::string& plugin)
{
   std::vector<std::string> of_map;
   std::vector<std::string> of_bestiary;

   for (const PluginExtra& extra : of_plugin(plugins_.open.added().extras, plugin))
   {
      (extra.kind == PluginExtra::kBestiaryTab ? of_bestiary : of_map).push_back(name_of_extra(extra));
   }

   if (of_map.empty() && of_bestiary.empty())
   {
      return std::nullopt;
   }

   auto row_of = [](const std::vector<std::string>& names, const char* label, std::function<void()> click)
   {
      return names.empty() ? std::nullopt
                           : std::optional(nodes::row({nodes::label(join(names, ", ")).with({.fills = true}),
                                                       nodes::button(label, std::move(click))}));
   };

   return nodes::group("In the Python editors", nodes::column({
      row_of(of_map, "Open the Python map editor", [this] { plugins_.programs.open_map_editor(); }),
      row_of(of_bestiary, "Open the Python bestiary editor", [this] { plugins_.programs.open_bestiary_editor(); }),
   }));
}

} // namespace jasper
