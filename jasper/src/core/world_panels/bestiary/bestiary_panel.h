/// @file
/// The Bestiary tab: the entries a game numbers, its dexes, what each entry tells, and the functions over them. Its own
/// tabs are in bestiary_tabs.h.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "bestiaries/bestiary.h"
#include "pages/engine_folder.h"
#include "plugin_panels/game_plugins.h"
#include "world_panels/bestiary/bestiary_tab.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class BestiaryPanel : public WorldPanel
{
public:
   /// @name Keys of its controls
   ///@{
   static constexpr const char* kHeading = "heading";
   static constexpr const char* kTabs = "bestiary tabs";
   static constexpr const char* kProblems = "problems";
   static constexpr const char* kNew = "New bestiary...";
   ///@}

   /// @param plugins  the open game's plugins, or null; they must outlive the panel
   BestiaryPanel(World& world, EngineFinder engine, GamePlugins* plugins = nullptr);
   ~BestiaryPanel() override;

   Node view() override;
   void leave() override;

   /// @name For its tabs
   ///@{

   /// The game's bestiary, or null.
   const Bestiary* current() const;

   /// Runs changes of the bestiary, which make their own undo steps; a refusal is told.
   /// @return whether they went through
   bool change(const std::string& label, const std::function<void(Bestiary& bestiary)>& work);

   /// Says that an action needs something chosen.
   void explain_missing(const std::string& action, const std::string& missing) const;

   /// Asks for a text that is not empty.
   void ask(const std::string& title, const std::string& label, const std::string& start,
            std::function<void(std::string)> then) const;
   void ask_form(const std::string& title, std::shared_ptr<Panel> form, std::function<void()> then) const;
   std::shared_ptr<WaitingWork> wait(double seconds, std::function<void()> work) const;
   ///@}

protected:
   Document* undo_target() const override;

private:
   /// Finds the bestiary the project names now.
   void resolve();
   void create();

   /// The tab in front, or null while one of a plugin is.
   BestiaryTab* shown_tab() const;

   /// The tabs the plugins add; they are in the Python editor.
   std::vector<PluginExtra> plugin_tabs() const;
   Node plugin_view();
   Node import_button(const BestiaryImporter& importer);

   /// Lets a plugin fill the bestiary from a file, as one undo step.
   void import_file(const BestiaryImporter& importer, const std::filesystem::path& file);
   void take_import(const BestiaryImporter& importer, const PluginAnswer& answer);
   void show_tab(const std::string& id);
   Node shown(const Bestiary& bestiary);
   std::optional<Node> function_button(const Bestiary& bestiary, const std::string& kind, const std::string& label,
                                       const std::string& tip);
   static std::string heading(const Bestiary& bestiary);
   Node problems(const Bestiary& bestiary);

   EngineFinder engine_;
   GamePlugins* plugins_;
   std::unique_ptr<Bestiary> bestiary_;
   std::string why_none_;
   std::vector<std::unique_ptr<BestiaryTab>> tabs_;
   std::string shown_;   ///< The id of the tab in front.

   /// Whether the last change made the bestiary, so Undo works on the project manifest.
   bool is_new_ = false;
};

} // namespace jasper
