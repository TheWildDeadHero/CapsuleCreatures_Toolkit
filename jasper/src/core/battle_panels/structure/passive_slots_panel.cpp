/// @file
/// The Passive slots panel.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/passive_slots.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int kNameColumn = 1;
constexpr const char* kNote =
   "A species names one passive per slot (Content > Species); a party member names the slot its creature has (Content "
   "> Parties). The generation list's passive_selector entry rolls one of the rolled slots; an unrolled slot is one "
   "only data or logic gives (a hidden passive). Type a name to rename it.";

class PassiveSlotsPanel : public BattlePanel
{
public:
   explicit PassiveSlotsPanel(BattlePage& page)
      : BattlePanel(page, "passive_slots", "Passive slots"), table_(*this, "passive slots")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<PassiveSlotRow> rows = passive_slots::rows(battle);
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         if (column == kNameColumn)
         {
            edit("Rename passive slot", [&] { passive_slots::rename(project(), at(rows, row).name, text); });
         }
      };
      actions.tick = [this, rows](int row, int, bool is_on)
      {
         edit("Passive slot rolled", [&] { passive_slots::set_rolled(project(), at(rows, row).name, is_on); });
      };
      actions.add = [this]
      {
         ask_name("Add passive slot", "", [this](const std::string& name)
         {
            edit("Add passive slot", [&] { passive_slots::add(project(), name); });
         }, "Name (a lower-case identifier)");
      };
      actions.remove = [this, rows](int row)
      {
         std::string name = at(rows, row).name;
         warned("Remove", name, std::nullopt, [this, name] { passive_slots::remove(project(), name); });
      };
      actions.move = [this, rows](int row, int by)
      {
         std::string name = at(rows, row).name;
         warned("Move", name, by, [this, name, by] { passive_slots::move(project(), name, by); });
      };

      Node table = table_.node(
         {{.title = "#"}, {.title = "Name", .is_text = true},
          {.title = "Rolled", .tip = "the generation list may roll this slot"}, {.title = word("species", true)},
          {.title = "Members"}},
         mapped(rows, [](const PassiveSlotRow& one)
         {
            return Cells{{std::to_string(one.index)}, {one.name}, box(one.is_rolled), {std::to_string(one.species)},
                         {std::to_string(one.members)}};
         }), actions);
      std::optional<int> now = table_.picked(count_of(rows));
      std::optional<Node> users;

      if (now)
      {
         const std::string& name = at(rows, *now).name;
         std::vector<std::string> names = passive_slots::users(battle, name);
         users = fields::note(message(name, " is used by: ", names.empty() ? "nothing" : join(names, ", ")));
      }

      return fields::page({
         fields::note(kNote),
         fields::note(passive_slots::budget(battle)),
         passive_slots::is_stated(battle) ? std::nullopt
                                          : std::optional(fields::note("The structure states no slots: the engine's "
                                                                       "one.")),
         table,
         users,
      });
   }

private:
   void warned(const std::string& what, const std::string& name, std::optional<int> by,
               const std::function<void()>& change)
   {
      std::string title = what + " passive slot";
      std::optional<std::string> question = passive_slots::saved_records_warning(project(), name, by);

      if (question)
      {
         question = message(*question, "\n\n", what, " it anyway?");
      }

      ask_first(title, question, what, [this, title, change] { edit(title, change); });
   }

   RowPart table_;
};

} // namespace

std::unique_ptr<BattlePanel> passive_slots_panel(BattlePage& page)
{
   return std::make_unique<PassiveSlotsPanel>(page);
}

} // namespace jasper::battle_edits::views
