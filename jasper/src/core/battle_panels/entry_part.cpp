/// @file
/// See entry_part.h.
#include "battle_panels/entry_part.h"

#include <utility>

#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr float kListWidth = 28;
constexpr size_t kButtonsAcross = 3;

} // namespace

EntryPart::EntryPart(BattlePanel& panel, std::string noun, EntryActions actions)
   : panel_(panel), noun_(std::move(noun)), actions_(std::move(actions))
{
}

std::string EntryPart::selected(const BattleProject& battle)
{
   std::vector<std::string> all = actions_.names(battle);

   if (!contains(all, picked_))
   {
      picked_ = all.empty() ? "" : all.front();
   }

   return picked_;
}

void EntryPart::pick(const std::string& name)
{
   picked_ = name;
}

Node EntryPart::list(const BattleProject& battle, const std::string& heading)
{
   std::string now = selected(battle);
   std::vector<std::string> all = actions_.names(battle);
   int place = index_of(all, now);
   bool is_one = place >= 0;

   std::vector<ListEntry> entries = mapped(all, [&](const std::string& name)
   {
      return ListEntry{
         .id = name,
         .text = actions_.line ? actions_.line(battle, name) : name,
         .tip = actions_.tip ? actions_.tip(battle, name) : "",
      };
   });
   Node shown = nodes::list(std::move(entries), now, [this](const std::string& name)
   {
      picked_ = name;
      panel_.refresh();
   }).with({.key = noun_ + " list", .fills = true});

   std::vector<Node> buttons;
   auto offer = [&](bool is_there, const std::string& label, bool is_enabled, std::function<void()> click)
   {
      if (is_there)
      {
         buttons.push_back(nodes::button(label, std::move(click))
                              .with({.key = message(label, " ", noun_), .enabled = is_enabled}));
      }
   };
   offer(actions_.add || actions_.ask_add, "New", true, [this] { start_new(); });
   offer(static_cast<bool>(actions_.copy), "Copy", is_one, [this, now] { start_copy(now); });
   offer(static_cast<bool>(actions_.rename), "Rename", is_one, [this, now] { start_rename(now); });
   offer(static_cast<bool>(actions_.remove), "Delete", is_one, [this, now] { start_remove(now); });
   offer(static_cast<bool>(actions_.move), "Up", place > 0, [this, now] { shift(now, -1); });
   offer(static_cast<bool>(actions_.move), "Down", is_one && place < count_of(all) - 1, [this, now] { shift(now, 1); });

   std::vector<Node> parts;

   if (!heading.empty())
   {
      parts.push_back(nodes::label(heading, TextStyle::Heading));
   }

   parts.push_back(std::move(shown));
   parts.push_back(nodes::rows(buttons, kButtonsAcross));
   return nodes::column(std::move(parts)).with({.key = noun_, .width = kListWidth});
}

Node EntryPart::beside(const BattleProject& battle, const std::function<Node(const std::string& name)>& form,
                       const std::optional<Node>& otherwise)
{
   std::string now = selected(battle);
   Node missing = otherwise.value_or(nodes::label(message("There is no ", noun_, " yet.")));
   Node shown = nodes::scroll(index_of(actions_.names(battle), now) >= 0 ? form(now) : missing);
   return nodes::split(true, {list(battle), shown.with({.key = "form", .fills = true})}).with({.fills = true});
}

void EntryPart::start_new()
{
   std::string title = "New " + noun_;

   if (actions_.ask_add)
   {
      actions_.ask_add();
   }
   else if (actions_.offers)
   {
      panel_.ask_one(title, "Name", actions_.offers(panel_.project()),
                     [this](const std::string& name) { add_named(name); });
   }
   else
   {
      panel_.ask_name(title, "", [this](const std::string& name) { add_named(name); });
   }
}

void EntryPart::add_named(const std::string& name)
{
   if (panel_.edit("New " + noun_, [&] { actions_.add(panel_.project(), name); }))
   {
      picked_ = name;
      panel_.refresh();
   }
}

void EntryPart::start_copy(const std::string& name)
{
   constexpr int kFirstCopy = 2;
   std::vector<std::string> all = actions_.names(panel_.project());
   int number = kFirstCopy;

   while (contains(all, message(name, " ", number)))
   {
      number++;
   }

   std::string made = message(name, " ", number);

   if (panel_.edit("Copy " + noun_, [&] { actions_.copy(panel_.project(), name, made); }))
   {
      picked_ = made;
      panel_.refresh();
   }
}

void EntryPart::start_rename(const std::string& old)
{
   panel_.ask_name("Rename", old, [this, old](const std::string& name)
   {
      panel_.ask_first("Rename", actions_.rename_question, "Rename", [this, old, name]
      {
         if (panel_.edit("Rename " + noun_, [&] { actions_.rename(panel_.project(), old, name); }))
         {
            picked_ = name;
            panel_.refresh();
         }
      });
   }, "New name");
}

void EntryPart::start_remove(const std::string& name)
{
   std::string title = "Delete " + noun_;
   std::optional<std::string> question = actions_.warning ? actions_.warning(panel_.project(), name) : std::nullopt;
   panel_.ask_first(title, question, "Delete", [this, title, name]
   {
      panel_.edit(title, [&] { actions_.remove(panel_.project(), name); });
   });
}

void EntryPart::shift(const std::string& name, int by)
{
   panel_.edit("Move " + noun_, [&] { actions_.move(panel_.project(), name, by); });
}

} // namespace jasper::battle_edits::views
