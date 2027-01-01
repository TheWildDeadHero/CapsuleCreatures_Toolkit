/// @file
/// A panel of the Battle page.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "panels/panel.h"

namespace jasper
{

class BattlePage;

} // namespace jasper

namespace jasper::battle_edits::views
{

/// The ids of the panels other panels bring to the front.
inline constexpr const char* kEffectsPanel = "effects";
inline constexpr const char* kFormulasPanel = "formulas";

class BattlePanel : public Panel
{
public:
   /// @param page  the page it is in, which must outlive it
   BattlePanel(BattlePage& page, std::string id, std::string title);

   const std::string& id() const;
   const std::string& title() const;

   /// Its title in the navigator, which may use the game's own words.
   virtual std::string shown_title() const;

   BattlePage& page() const;

   /// The open battle; throws DocumentError when there is none.
   BattleProject& project() const;

   /// The file it edits most, or null while no battle is open.
   Document* edited() const;

   /// The file Undo and Redo work on, or null.
   Document* undo_document() const;

   Node view() final;

   /// Chooses what the panel shows by a name, such as an owner of effect logic.
   /// @return whether there is such a thing
   virtual bool pick(const std::string& name);

   /// Called when the panel, or the page, leaves the front: what runs by itself stops.
   virtual void stop();

   /// Called when files of the battle were saved.
   virtual void saved();

   /// Whether something typed waits to be taken over.
   virtual bool has_typed() const;

   /// Takes over what was typed.
   virtual void take_typed();

   /// Called when a battle is opened or closed: what was read of the one before goes.
   virtual void reset();

   /// Changes the battle as one step to undo. A refusal becomes a message.
   /// @return whether it went through
   bool edit(const std::string& label, const std::function<void()>& change);

   /// The same for a change of the formulas and pipelines.
   bool edit_rules(const std::string& label, const std::function<void()>& change);

   /// @name Questions, for the parts a panel is made of
   ///@{

   /// Asks for a name. An empty one, or the one it starts with, changes nothing.
   void ask_name(const std::string& title, const std::string& start, std::function<void(std::string)> then,
                 const std::string& question = "Name") const;

   /// Asks for a text; an empty one changes nothing.
   void ask_value(const std::string& title, const std::string& question, const std::string& start,
                  std::function<void(std::string)> then) const;

   /// Asks for one of some texts.
   void ask_one(const std::string& title, const std::string& question, const std::vector<std::string>& choices,
                std::function<void(std::string)> then) const;

   /// Goes on at once without a question.
   void ask_first(const std::string& title, const std::optional<std::string>& question, const std::string& action,
                  std::function<void()> then) const;

   /// Asks for a file to read.
   void ask_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const;

   /// Asks where to write a file.
   void ask_target(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const;
   void ask_form(const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
                 std::function<void()> then) const;
   ///@}

   /// Runs work some time later.
   std::shared_ptr<WaitingWork> wait(double seconds, std::function<void()> work) const;

   /// Runs a change outside the battle's own files. A refusal becomes a message.
   bool try_change(const std::string& label, const std::function<void()>& change) const;

   /// Keeps what a control is given in something the panel shows, then shows the panel again.
   /// @param kept  outlives the view
   template <typename T>
   std::function<void(const T&)> keeps(T& kept) const
   {
      return [this, &kept](const T& value)
      {
         kept = value;
         refresh();
      };
   }

   /// Shows a line in the status bar.
   void report(const std::string& line) const;

   /// Says why an answer isn't taken, and shows what stayed.
   void refuse(const std::string& line) const;

   /// The game's word for something.
   std::string word(const std::string& concept_name, bool many = false) const;

protected:
   /// The file the panel edits most: the structure, unless it says another.
   virtual Document& document(const BattleProject& battle) const;

   virtual Node build(BattleProject& battle) = 0;

private:
   BattlePage& page_;
   std::string id_;
   std::string title_;

   /// What the last edit changed, when that was another file than the panel's.
   std::weak_ptr<Document> last_changed_;
};

/// A panel that edits the battle's content.
class ContentPanel : public BattlePanel
{
public:
   using BattlePanel::BattlePanel;

protected:
   Document& document(const BattleProject& battle) const override;
};

/// A panel that edits the formulas and pipelines.
class RulesPanel : public BattlePanel
{
public:
   using BattlePanel::BattlePanel;

protected:
   Document& document(const BattleProject& battle) const override;
};

} // namespace jasper::battle_edits::views
