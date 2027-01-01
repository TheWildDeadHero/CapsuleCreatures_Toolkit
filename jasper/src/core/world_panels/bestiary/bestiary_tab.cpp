/// @file
/// See bestiary_tab.h.
#include "world_panels/bestiary/bestiary_tab.h"

#include <utility>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"

namespace jasper
{

namespace
{

constexpr float kListWidth = 26;
constexpr size_t kButtonsAcross = 3;
constexpr size_t kChecksAcross = 3;
constexpr int kUp = -1;
constexpr int kDown = 1;

} // namespace

BestiaryTab::BestiaryTab(BestiaryPanel& panel, std::string id, std::string title)
   : panel_(panel), id_(std::move(id)), title_(std::move(title))
{
}

const std::string& BestiaryTab::id() const
{
   return id_;
}

const std::string& BestiaryTab::title() const
{
   return title_;
}

void BestiaryTab::stop()
{
}

BestiaryPanel& BestiaryTab::panel() const
{
   return panel_;
}

std::string BestiaryTab::kept_choice(const std::string& before, const std::vector<std::string>& names)
{
   return contains(names, before) ? before : names.empty() ? "" : names.front();
}

std::vector<ListEntry> BestiaryTab::entry_list(const Bestiary& bestiary)
{
   return mapped(bestiary.entries(), [](const json::Object* entry)
   {
      std::string key = entry->text_or(bestiaries::kKey, "");
      return ListEntry{.id = key, .text = key + in_brackets(entry->text_or(bestiaries::kSpecies, ""))};
   });
}

std::string BestiaryTab::in_brackets(const std::string& species)
{
   return species.empty() ? "" : message("  (", species, ")");
}

Node BestiaryTab::panes(Node list, Node detail)
{
   return nodes::split(true, {list.with({.width = kListWidth}), detail.with({.fills = true})}).with({.fills = true});
}

Node BestiaryTab::list(const std::string& key, std::vector<ListEntry> entries, std::string& chosen) const
{
   return nodes::list(std::move(entries), chosen, [this, &chosen](const std::string& id)
   {
      chosen = id;
      panel_.refresh();
   }).with({.key = key, .fills = true});
}

std::vector<Node> BestiaryTab::movers(const std::string& key, const std::function<void(int by)>& move,
                                      const std::string& up_tip, const std::string& down_tip)
{
   return {
      nodes::button("Up", [move] { move(kUp); }).with({.key = key + " up", .tip = up_tip}),
      nodes::button("Down", [move] { move(kDown); })
         .with({.key = key + " down", .tip = down_tip.empty() ? up_tip : down_tip}),
   };
}

Node BestiaryTab::part_buttons(const NamedEdits& edits, const std::function<void()>& add, const std::string& add_tip,
                               std::string& chosen) const
{
   const std::string& word = edits.word;
   std::vector<Node> buttons = {
      nodes::button("Add", add).with({.key = "add " + word, .tip = add_tip}),
      nodes::button("Rename", [this, edits, &chosen]
      {
         std::string title = "Rename " + edits.word;

         if (chosen.empty())
         {
            panel_.explain_missing(title, edits.word);
            return;
         }

         panel_.ask(title, "New name", chosen, [this, edits, title, old = chosen, &chosen](const std::string& name)
         {
            if (panel_.change(title, [&](Bestiary& bestiary) { edits.rename(bestiary, old, name); }))
            {
               chosen = name;
               panel_.refresh();
            }
         });
      }).with({.key = "rename " + word, .tip = edits.rename_tip}),
      nodes::button("Remove", [this, edits, &chosen]
      {
         change_chosen("Remove " + edits.word, edits.word, chosen, edits.remove);
      }).with({.key = "remove " + word, .tip = edits.remove_tip}),
   };
   append(buttons, movers(word, [this, edits, &chosen](int by)
   {
      change_chosen("Move " + edits.word, edits.word, chosen, [&](Bestiary& bestiary, const std::string& name)
      {
         edits.move(bestiary, name, by);
      });
   }));
   return nodes::rows(buttons, kButtonsAcross);
}

void BestiaryTab::add_named(const std::string& word, std::string& chosen, const NamedChange& add) const
{
   std::string title = "Add " + word;
   panel_.ask(title, message("Name of the new ", word), "", [this, title, add, &chosen](const std::string& name)
   {
      if (panel_.change(title, [&](Bestiary& bestiary) { add(bestiary, name); }))
      {
         chosen = name;
         panel_.refresh();
      }
   });
}

bool BestiaryTab::change_chosen(const std::string& action, const std::string& missing, const std::string& chosen,
                                const NamedChange& change) const
{
   if (chosen.empty())
   {
      panel_.explain_missing(action, missing);
      return false;
   }

   // The view made after the change may choose another.
   std::string name = chosen;
   return panel_.change(action, [&](Bestiary& bestiary) { change(bestiary, name); });
}

Node BestiaryTab::checks(const std::string& key, const std::vector<std::string>& names,
                         const std::vector<std::string>& ticked,
                         const std::function<void(const std::vector<std::string>& ticked)>& change)
{
   std::vector<Node> boxes;

   for (const std::string& name : names)
   {
      boxes.push_back(nodes::check(name, contains(ticked, name), [name, ticked, change](bool is_on)
      {
         std::vector<std::string> now = kept(ticked, [&](const std::string& one) { return one != name; });

         if (is_on)
         {
            now.push_back(name);
         }

         change(now);
      }).with({.key = message(key, " ", name)}));
   }

   return nodes::rows(boxes, kChecksAcross);
}

std::function<void(int row)> BestiaryTab::choose_row(const std::vector<std::string>& names, std::string& chosen) const
{
   return [this, names, &chosen](int row)
   {
      chosen = row >= 0 && row < count_of(names) ? at(names, row) : "";
      panel_.refresh();
   };
}

} // namespace jasper
