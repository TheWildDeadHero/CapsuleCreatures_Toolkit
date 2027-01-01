/// @file
/// The plugins of the open game. Their manifests are read at once; what their Python code declares is asked when the
/// game is opened, beside the window.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "documents/workspace.h"
#include "panels/panel.h"
#include "plugins/contributions.h"
#include "plugins/plugin_data.h"
#include "plugins/plugin_host.h"
#include "plugins/plugin_manifest.h"

namespace jasper
{

/// A question that is asked beside the window, and its answers once it was.
class PluginQuestion
{
public:
   explicit PluginQuestion(PluginRequest request);

   /// Asks; it throws nothing.
   void run();

   const std::vector<PluginAnswer>& answers() const;

private:
   PluginRequest request_;
   std::vector<PluginAnswer> answers_;
};

/// It shows nothing itself, but asks in the window's background.
class OpenPlugins : public Panel
{
public:
   /// @param places          where the Python editor may be besides the engine and the game, such as the program
   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   OpenPlugins(std::vector<std::filesystem::path> places, std::filesystem::path shipped_engine);

   Node view() override;

   /// Reads the manifests of a game's plugins.
   /// @param project    its project manifest
   /// @param workspace  its documents
   void open(std::shared_ptr<Document> project, std::shared_ptr<Workspace> workspace);

   /// Lets go of the game.
   void close();

   /// Reads everything again.
   void reload();

   /// Asks the plugins' code what they declare, once for a game.
   /// @param then  goes on when it is known; not called when another game is open by then; may be empty
   void load(std::function<void()> then = {});

   /// The open game's project manifest, or null.
   const std::shared_ptr<Document>& project() const;

   /// The open game's documents; only while one is open.
   Workspace& workspace() const;

   /// The plugins the game lists.
   const std::vector<GamePlugin>& plugins() const;

   /// Why the list or the plugins' code could not be read; empty when they could.
   const std::string& problem() const;

   /// What the plugins add.
   const Contributions& added() const;

   /// The plugins' data, or null before their connectors are known.
   PluginData* data() const;

   /// Connectors that could not be read.
   const std::vector<std::string>& broken_connectors() const;

   /// Whether the plugins' code has been asked.
   bool is_loaded() const;

   /// Whether a plugin of the game has a connector.
   bool has_connector() const;

   /// Why a plugin is not used, or nothing.
   std::optional<std::string> problem_of(const GamePlugin& plugin) const;

   /// What did not load, with the plugin's folder.
   std::vector<std::string> failures() const;

   /// A plugin's name for the user.
   std::string title_of(const std::string& id) const;

   /// What the plugins' code and the Python editor need to run; throws DocumentError without an engine.
   PluginTools tools() const;

   /// A question to the plugins, with the game as it is in the editor; throws DocumentError without an engine.
   std::shared_ptr<PluginQuestion> question(const std::vector<PluginCall>& calls) const;

   /// Follows a rename in the battle data into the plugins' blocks and what their own code knows, as part of the edit
   /// it is called in. Throws DocumentError when a plugin fails.
   /// @param list   the battle data's list, such as "moves"
   /// @param name   the entry's new name, or nothing to only look it up
   /// @param label  what the change is called
   /// @return where the name was found
   std::vector<std::string> follow_battle_rename(const std::string& list, const std::string& old,
                                                 const std::optional<std::string>& name, const std::string& label);

private:
   void forget();
   void look();

   /// Asks the plugins' code at once, for an edit that needs the answer.
   void load_now();
   std::shared_ptr<PluginQuestion> declarations() const;
   void take(const std::vector<PluginAnswer>& answers);

   /// Shows the answer and lets everyone go on who waited for it.
   void settle();

   std::vector<std::filesystem::path> places_;
   std::filesystem::path shipped_engine_;
   std::shared_ptr<Document> project_;
   std::shared_ptr<Workspace> workspace_;
   std::vector<GamePlugin> plugins_;
   std::string problem_;
   Contributions added_;
   std::unique_ptr<PluginData> data_;
   std::vector<std::string> broken_connectors_;
   bool is_loaded_ = false;
   bool is_asking_ = false;

   /// Grows with every game and every reload, so an answer to an older question is told apart.
   int asked_for_ = 0;
   std::vector<std::function<void()>> waiting_;
};

} // namespace jasper
