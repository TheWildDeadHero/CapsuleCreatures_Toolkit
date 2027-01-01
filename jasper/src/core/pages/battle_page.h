/// @file
/// The Battle page: a game's battle data, in panels for its content, its structure and its logic.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battles/battle_project.h"
#include "pages/studio_page.h"

namespace jasper
{

class BattlePage : public StudioPage
{
public:
   /// @name Keys of its parts
   ///@{
   static constexpr const char* kNavigator = "navigator";
   static constexpr const char* kStatus = "status";
   ///@}

   static constexpr const char* kId = "battle";

   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   explicit BattlePage(const std::filesystem::path& shipped_engine = {});
   ~BattlePage() override;

   /// Asks for the parts of new battle data and makes it, then goes on with its file; empty: the page can't.
   std::function<void(std::function<void(std::filesystem::path)> then)> on_new_battle;

   /// Goes on once the page's unsaved changes are settled; empty: at once.
   std::function<void(std::function<void()> then)> on_settle;

   /// Shows the code page of the open game; empty: there is no game.
   std::function<void()> on_show_code_page;

   /// The open battle, or null.
   battle_edits::BattleProject* project() const;

   /// What keeps the battle from compiling, or nothing. It is kept until something changes.
   std::optional<std::string> problem() const;

   /// The id of the panel in front; behind a panel of a plugin the one before it.
   const std::string& panel() const;

   /// Brings a panel to the front.
   void show_panel(const std::string& id);

   /// Shows an owner of effect logic in the Effects panel.
   void open_logic(const std::string& owner);

   /// Shows a line of a source of effect logic in the same panel.
   void open_logic_text(const std::string& file, int line);

   /// Shows a formula in the Formulas panel.
   void open_formula(const std::string& name);

   std::string id() const override;
   std::string title() const override;
   std::string file_key() const override;
   Node view() override;
   std::vector<Panel*> inner_panels() override;
   std::vector<PageMenu> menus() override;
   bool dirty() const override;
   void save() override;
   void undo() override;
   void redo() override;
   std::string front_tab() const override;
   void bring_front(const std::string& id) override;
   std::optional<std::string> undo_label() const override;
   std::optional<std::string> redo_label() const override;
   void leave() override;

protected:
   void open_file(const std::filesystem::path& path) override;
   void close_file() override;

private:
   using Panels = std::vector<std::unique_ptr<battle_edits::views::BattlePanel>>;

   /// Panels that edit one file, mostly.
   struct Group
   {
      std::string id;
      std::string title;
      Panels panels;
   };

   void add_group(const std::string& id, const std::string& title, Panels panels);

   /// The panel with an id, or null.
   battle_edits::views::BattlePanel* find(const std::string& id) const;
   battle_edits::views::BattlePanel& front() const;
   Document* document_of(const Group& group) const;

   Node closed_view();
   Node navigator();
   Node status_line() const;
   std::optional<Node> old_forms();

   /// Every panel, group by group.
   std::vector<battle_edits::views::BattlePanel*> all_panels() const;

   void settled(std::function<void()> then) const;
   void make_battle();
   void choose_battle();
   void open_battle(const std::filesystem::path& path);
   void split(const std::filesystem::path& path);
   void migrate();
   void validate();

   std::filesystem::path shipped_engine_;
   std::unique_ptr<battle_edits::BattleProject> project_;
   std::vector<Group> groups_;
   std::string panel_;

   /// The plugin's panel shown instead (empty: none).
   std::string plugin_panel_;

   /// A file whose structure has to move to a file of its own first, or nothing.
   std::optional<std::filesystem::path> single_file_;

   struct Checked
   {
      std::string revisions;
      std::optional<std::string> problem;
   };

   mutable std::optional<Checked> checked_;
};

} // namespace jasper
