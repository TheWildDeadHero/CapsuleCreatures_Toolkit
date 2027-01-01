/// @file
/// See entry_panel.h.
#include "battle_panels/entry_panel.h"

#include <utility>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/terms.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kSpeciesQuestion =
   "Renaming a species changes its key (species:NAME), so saved creatures of the old name no longer match it. Rename "
   "anyway?";

} // namespace

EntryActions entry_actions(const std::string& kind)
{
   EntryActions actions;
   actions.names = [kind](const BattleProject& battle) { return battle.names(kind); };
   actions.add = [kind](BattleProject& battle, const std::string& name)
   {
      battle_entries::add(battle, kind, {.name = name});
   };
   actions.copy = [kind](BattleProject& battle, const std::string& old, const std::string& name)
   {
      battle_entries::add(battle, kind, {.name = name, .copy_of = old});
   };
   actions.rename = [kind](BattleProject& battle, const std::string& old, const std::string& name)
   {
      battle_entries::rename(battle, kind, old, name);
   };
   actions.remove = [kind](BattleProject& battle, const std::string& name)
   {
      battle_entries::remove(battle, kind, name);
   };
   actions.move = [kind](BattleProject& battle, const std::string& name, int by)
   {
      battle_entries::move(battle, kind, name, by);
   };

   if (kind == battle_kinds::kSpecies)
   {
      actions.rename_question = kSpeciesQuestion;
   }

   return actions;
}

EntryPanel::EntryPanel(BattlePage& page, std::string id, std::string title, std::string kind)
   : ContentPanel(page, std::move(id), std::move(title)), kind_(std::move(kind)),
     entries_(*this, battle_kinds::singular(kind_), entry_actions(kind_))
{
}

std::string EntryPanel::shown_title() const
{
   return page().project() != nullptr ? terms::kind_word(project(), kind_, true) : title();
}

bool EntryPanel::pick(const std::string& name)
{
   entries_.pick(name);
   return page().project() != nullptr && shown_entry() == name;
}

std::string EntryPanel::shown_entry()
{
   return entries_.selected(project());
}

Node EntryPanel::build(BattleProject& battle)
{
   return entries_.beside(battle, [&](const std::string& name)
   {
      return form(battle, name, battle_entries::entry(battle, kind_, name));
   });
}

void EntryPanel::set(const std::string& key, const json::Value& value, const std::string& label)
{
   std::string name = shown_entry();

   if (!name.empty() && battle_entries::entry(project(), kind_, name).get(key) != value)
   {
      edit(label.empty() ? "Set " + key : label,
           [&] { battle_entries::set(project(), kind_, name, key, value); });
   }
}

} // namespace jasper::battle_edits::views
