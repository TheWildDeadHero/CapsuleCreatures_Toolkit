/// @file
/// The Other data panel: the sections of the battle that have no panel of their own, as text.
#include <memory>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/json_part.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

EntryActions trait_actions()
{
   return {
      .names = [](const BattleProject& battle) { return battle.names(battle_kinds::kTraits); },
      .add = [](BattleProject& battle, const std::string& name)
      {
         battle_entries::add(battle, battle_kinds::kTraits, {.name = name});
      },
      .remove = [](BattleProject& battle, const std::string& name)
      {
         battle_entries::remove(battle, battle_kinds::kTraits, name);
      },
   };
}

class DataPanel : public BattlePanel
{
public:
   explicit DataPanel(BattlePage& page)
      : BattlePanel(page, "data", "Other data"), traits_(*this, "trait", trait_actions()), text_(*this)
   {
   }

protected:
   Document& document(const BattleProject& battle) const override
   {
      return battle.part_of(section_);
   }

   Node build(BattleProject& battle) override
   {
      std::vector<std::string> sections = {battle_kinds::kTraits, "rules", "stats", "growth", "monster_layout"};
      Node head = fields::row({
         fields::choice("Section", sections, section_, keeps(section_)),
         fields::note("In " + document(battle).path().filename().string()),
      });

      if (section_ == battle_kinds::kTraits)
      {
         return nodes::column({head, traits_.beside(battle, [&](const std::string& name)
         {
            return text_.node("trait " + name, battle_entries::entry(battle, section_, name),
                              [this, name](const json::Value& value) { set_trait(name, value); });
         })}).with({.fills = true});
      }

      Node text = text_.node(section_, battle.data_of(section_).get(section_), [this](const json::Value& value)
      {
         edit("Edit " + section_, [&] { project().live(section_).set(section_, value); });
      });
      return nodes::column({head, nodes::scroll(text).with({.fills = true})}).with({.fills = true});
   }

private:
   void set_trait(const std::string& old, const json::Value& value)
   {
      const json::Object* entry = value.object();
      std::string name = entry != nullptr ? trimmed(entry->text_or(kName, "")) : "";

      if (name.empty())
      {
         report("An entry is an object with a \"name\".");
         return;
      }

      bool is_done = edit("Edit trait", [&]
      {
         const std::string kind = battle_kinds::kTraits;

         if (name != old)
         {
            battle_entries::rename(project(), kind, old, name);
         }

         battle_entries::edit_entry(project(), kind, name) = json::Object{{kName, name}};

         for (const auto& [key, given] : *entry)
         {
            if (key != kName)
            {
               battle_entries::set(project(), kind, name, key, given);
            }
         }
      });

      if (is_done)
      {
         traits_.pick(name);
         refresh();
      }
   }

   EntryPart traits_;
   JsonPart text_;
   std::string section_ = battle_kinds::kTraits;
};

} // namespace

std::unique_ptr<BattlePanel> data_panel(BattlePage& page)
{
   return std::make_unique<DataPanel>(page);
}

} // namespace jasper::battle_edits::views
