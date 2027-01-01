/// @file
/// See battle_panel.h.
#include "battle_panels/battle_panel.h"

#include <algorithm>

#include "battles/structure/terms.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

bool holds(const std::vector<std::shared_ptr<Document>>& documents, const std::shared_ptr<Document>& wanted)
{
   return std::ranges::find(documents, wanted) != documents.end();
}

} // namespace

BattlePanel::BattlePanel(BattlePage& page, std::string id, std::string title)
   : page_(page), id_(std::move(id)), title_(std::move(title))
{
}

const std::string& BattlePanel::id() const
{
   return id_;
}

const std::string& BattlePanel::title() const
{
   return title_;
}

std::string BattlePanel::shown_title() const
{
   return title_;
}

BattlePage& BattlePanel::page() const
{
   return page_;
}

BattleProject& BattlePanel::project() const
{
   if (page_.project() == nullptr)
   {
      throw DocumentError("no battle data is open");
   }

   return *page_.project();
}

Document& BattlePanel::document(const BattleProject& battle) const
{
   return battle.structure();
}

Document& ContentPanel::document(const BattleProject& battle) const
{
   return battle.battle();
}

Document& RulesPanel::document(const BattleProject& battle) const
{
   return battle.ruleset();
}

Document* BattlePanel::edited() const
{
   return page_.project() != nullptr ? &document(*page_.project()) : nullptr;
}

Document* BattlePanel::undo_document() const
{
   if (page_.project() == nullptr)
   {
      return nullptr;
   }

   std::shared_ptr<Document> other = last_changed_.lock();
   bool is_open = other != nullptr && holds(page_.project()->edited_documents(), other);
   return is_open && other->undo_label() ? other.get() : edited();
}

Node BattlePanel::view()
{
   if (page_.project() == nullptr)
   {
      return nodes::label("No battle data is open.");
   }

   try
   {
      return build(*page_.project());
   }
   catch (const StudioError& error)
   {
      // A file written by hand may hold parts that cannot be shown.
      return nodes::label(error.what(), TextStyle::Error);
   }
}

bool BattlePanel::pick(const std::string&)
{
   return false;
}

void BattlePanel::stop()
{
}

void BattlePanel::saved()
{
}

bool BattlePanel::has_typed() const
{
   return false;
}

void BattlePanel::take_typed()
{
}

void BattlePanel::reset()
{
   last_changed_.reset();
}

bool BattlePanel::edit(const std::string& label, const std::function<void()>& change)
{
   if (page_.project() == nullptr)
   {
      return false;
   }

   BattleProject& battle = *page_.project();
   std::map<const Document*, int> before;

   for (const std::shared_ptr<Document>& one : battle.edited_documents())
   {
      before[one.get()] = one->revision();
   }

   // Undo works on what the edit changed, and the view is made while it ends.
   return attempt(label, [&]
   {
      battle.edit(label, change);
      std::shared_ptr<Document> other;

      for (const std::shared_ptr<Document>& one : battle.edited_documents())
      {
         auto known = before.find(one.get());

         if (known != before.end() && known->second == one->revision())
         {
            continue;
         }

         if (one.get() == edited())
         {
            last_changed_.reset();
            return;
         }

         other = other != nullptr ? other : one;
      }

      last_changed_ = other;
   });
}

bool BattlePanel::edit_rules(const std::string& label, const std::function<void()>& change)
{
   return edit(label, [&] { project().ruleset().edit(label, change); });
}

void BattlePanel::ask_name(const std::string& title, const std::string& start, std::function<void(std::string)> then,
                           const std::string& question) const
{
   ask_text(title, question, start, [start, then = std::move(then)](const std::string& name)
   {
      if (!name.empty() && name != start)
      {
         then(name);
      }
   });
}

void BattlePanel::ask_value(const std::string& title, const std::string& question, const std::string& start,
                            std::function<void(std::string)> then) const
{
   ask_text(title, question, start, [then = std::move(then)](const std::string& text)
   {
      if (!text.empty())
      {
         then(text);
      }
   });
}

void BattlePanel::ask_one(const std::string& title, const std::string& question,
                          const std::vector<std::string>& choices, std::function<void(std::string)> then) const
{
   if (choices.empty())
   {
      report(message(title, ": nothing to choose from"));
      return;
   }

   auto chosen = std::make_shared<std::string>(choices.front());
   auto form = std::make_shared<FormPanel>([chosen, question, choices](const FormPanel& panel)
   {
      return nodes::choice(question, choices, *chosen, [chosen, &panel](const std::string& name)
      {
         *chosen = name;
         panel.refresh();
      }).with({.key = "choice"});
   });
   show_form(title, std::move(form), "Choose", [chosen, then = std::move(then)] { then(*chosen); });
}

void BattlePanel::ask_first(const std::string& title, const std::optional<std::string>& question,
                            const std::string& action, std::function<void()> then) const
{
   if (question)
   {
      confirm(title, *question, action, std::move(then));
   }
   else
   {
      then();
   }
}

void BattlePanel::ask_form(const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
                           std::function<void()> then) const
{
   show_form(title, std::move(form), action, std::move(then));
}

void BattlePanel::ask_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const
{
   Panel::open_file(question, std::move(then));
}

void BattlePanel::ask_target(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const
{
   save_file(question, std::move(then));
}

std::shared_ptr<WaitingWork> BattlePanel::wait(double seconds, std::function<void()> work) const
{
   return later(seconds, std::move(work));
}

bool BattlePanel::try_change(const std::string& label, const std::function<void()>& change) const
{
   return attempt(label, change);
}

void BattlePanel::report(const std::string& line) const
{
   say(line);
}

void BattlePanel::refuse(const std::string& line) const
{
   say(line);
   refresh();
}

std::string BattlePanel::word(const std::string& concept_name, bool many) const
{
   return terms::word(project(), concept_name, many);
}

} // namespace jasper::battle_edits::views
