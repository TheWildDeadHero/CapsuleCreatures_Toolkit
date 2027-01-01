/// @file
/// The Scripts page: a game's script sources, checked with the engine's rules while they are written.
///
/// On the left the outline, in the middle the sources with their problems below, on the right the settings of the
/// manifest and the placeholders of the texts.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "pages/studio_page.h"
#include "scripts/script_colors.h"
#include "scripts/script_project.h"
#include "scripts/script_surroundings.h"
#include "scripts/script_words.h"

namespace jasper
{

class ScriptsPage : public StudioPage
{
public:
   /// @name The keys of its controls and tabs; a source's key is followed by its path
   ///@{
   static constexpr const char* kOutline = "outline";
   static constexpr const char* kSource = "source";
   static constexpr const char* kProblems = "problems";
   static constexpr const char* kSettings = "settings";
   static constexpr const char* kPlaceholders = "placeholders";
   ///@}

   /// Changes the open scripts.
   using Change = std::function<void(ScriptProject&, const ScriptSurroundings&)>;

   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   explicit ScriptsPage(const std::filesystem::path& shipped_engine = {});

   /// @name The open scripts, what they are checked against and what the last check found; null while none are open
   ///@{
   const ScriptProject* project() const;
   const ScriptSurroundings* surroundings() const;
   const ScriptCheck* checked() const;
   ///@}

   /// Runs a change of the scripts, checks them again and shows them. A refusal is told under a title.
   /// @param reads_again  whether the manifest names other files afterwards
   /// @return whether it went through
   bool change(const std::string& title, const Change& work, bool reads_again = false);

   /// The buttons of the settings tab that work on the sources.
   Node tools();

   std::string id() const override;
   std::string title() const override;
   std::string file_key() const override;
   Node view() override;
   std::vector<Panel*> inner_panels() override;
   std::vector<PageMenu> menus() override;
   void appear() override;
   bool dirty() const override;
   void save() override;
   void undo() override;
   void redo() override;
   std::optional<std::string> undo_label() const override;
   std::optional<std::string> redo_label() const override;

protected:
   void open_file(const std::filesystem::path& path) override;
   void close_file() override;

private:
   /// Everything that is there while scripts are open.
   struct Open
   {
      ScriptProject project;
      ScriptSurroundings surroundings;
      ScriptWords words;
      ScriptColors colors;
      ScriptCheck check;
   };

   ScriptSurroundings read_surroundings(const ScriptProject& project) const;
   void read_again();

   /// Checks the sources as they are in the editor.
   void check_sources();
   void type(const std::string& source, const std::string& text);
   void step(void (ScriptProject::*work)());

   /// @name What the menus and buttons do
   ///@{
   void new_scripts();
   void open_scripts();
   void save_source();
   void declare();
   void ask_rename();
   void ask_new_name(const std::string& old_name);
   void rename(const std::string& old_name, const std::string& name);
   void add_source();
   void remove_source();
   void insert(const std::string& text);
   ///@}

   /// Shows a source at a place.
   void go_to(const std::string& file, int line, int column = 1);
   void open_entry(const std::string& id);
   void show_source(const std::string& source);

   /// The declaration of an entry of the outline, or null.
   const ScriptOutline::Item* item_of(const std::string& id) const;

   /// Whether the source shown can be changed.
   bool can_edit() const;

   Node closed_view();
   Node outline_view();
   Node sources_view();
   CodeNode code_view(const std::string& source);
   Node problems_view();
   Node side_view();

   std::filesystem::path shipped_engine_;
   std::optional<Open> open_;
   std::shared_ptr<WaitingWork> waiting_;

   std::string source_;   ///< The source shown (empty: none).
   std::string picked_;   ///< The outline's picked entry (empty: none).
   std::string side_ = kSettings;
   std::optional<CodeNode::Target> target_;
   std::optional<CodeNode::Insertion> insertion_;
   int last_request_ = 0;   ///< The number of the last target or insertion.
   std::unique_ptr<Panel> settings_;
   std::unique_ptr<Panel> placeholders_;
};

} // namespace jasper
