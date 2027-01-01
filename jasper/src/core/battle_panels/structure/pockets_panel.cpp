/// @file
/// The Pockets panel: what the bag is made of.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/pockets.h"
#include "collections.h"
#include "compilers/battles/inventory_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNoPocket = "(no pocket)";
constexpr const char* kNote =
   "The bag is the pockets one after another: each holds as many distinct items as its slots, up to its most of one "
   "item each. An item names its pocket on Content > Items (an item without one cannot go into the bag). Saved games "
   "keep their bag by slot: changing the pockets makes older saves another game's.";

enum Column
{
   kNameColumn = 1,
   kLabelColumn,
   kCapacityColumn,
   kQuantityColumn,
   kSortColumn,
};

class PocketsPanel : public BattlePanel
{
public:
   explicit PocketsPanel(BattlePage& page) : BattlePanel(page, "pockets", "Pockets"), table_(*this, "pockets")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<PocketRow> rows = pockets::rows(battle);
      auto [budget, is_over] = pockets::budget(battle);
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row).name, column, trimmed(text));
      };
      actions.add = [this]
      {
         ask_name("Add pocket", "", [this](const std::string& name)
         {
            edit("Add pocket", [&] { pockets::add(project(), name); });
         }, "Name (a lower-case identifier)");
      };
      actions.remove = [this, rows](int row)
      {
         edit("Remove pocket", [&] { pockets::remove(project(), at(rows, row).name); });
      };
      actions.move = [this, rows](int row, int by)
      {
         edit("Move pocket", [&] { pockets::move(project(), at(rows, row).name, by); });
      };
      actions.more = [this, rows](std::optional<int> row) { return std::vector<Node>{mover(rows, row)}; };

      Rows cells;

      for (const PocketRow& one : rows)
      {
         cells.push_back({{std::to_string(cells.size())}, {one.name}, {one.label}, {std::to_string(one.capacity)},
                          {std::to_string(one.quantity_max)}, {one.sort}, {std::to_string(one.first)},
                          {std::to_string(one.items)}});
      }

      Node table = table_.node(
         {{.title = "#"}, {.title = "Name", .is_text = true}, {.title = "Label", .is_text = true},
          {.title = "Slots", .is_text = true}, {.title = "Most of one", .is_text = true},
          {.title = "Sort", .options = battles::inventory_compiler::sort_rules()}, {.title = "First slot"},
          {.title = "Items"}},
         std::move(cells), actions);
      std::optional<int> now = table_.picked(count_of(rows));
      std::optional<Node> users;

      if (now)
      {
         const std::string& name = at(rows, *now).name;
         std::vector<std::string> items = pockets::users(battle, name);
         users = fields::note(message(name, " holds: ", items.empty() ? "no item" : join(items, ", ")));
      }

      return fields::page({fields::note(kNote), fields::note_or_error(budget, is_over), table, users});
   }

private:
   Node mover(const std::vector<PocketRow>& rows, std::optional<int> row)
   {
      std::string from = row ? at(rows, *row).name : "";
      std::vector<std::string> others = without(mapped(rows, &PocketRow::name), {from});
      others.emplace_back(kNoPocket);
      return nodes::button("Move items", [this, from, others]
      {
         ask_one("Move items", "To", others, [this, from](const std::string& to)
         {
            edit("Move items", [&]
            {
               pockets::move_items(project(), from, to == kNoPocket ? std::nullopt : std::optional(to));
            });
         });
      }).with({.enabled = row && at(rows, *row).items > 0});
   }

   void change(const std::string& name, int column, const std::string& text)
   {
      std::string key = column == kLabelColumn      ? kLabel
                        : column == kCapacityColumn ? pockets::kCapacity
                        : column == kQuantityColumn ? pockets::kQuantity
                                                    : pockets::kSort;
      std::optional<int64_t> number = fields::typed(text);

      if (column == kNameColumn)
      {
         edit("Rename pocket", [&] { pockets::rename(project(), name, text); });
      }
      else if (column == kLabelColumn || column == kSortColumn)
      {
         edit("Pocket " + key, [&] { pockets::set(project(), name, key, text); });
      }
      else if (number)
      {
         edit("Pocket " + key, [&] { pockets::set(project(), name, key, *number); });
      }
      else
      {
         refuse(message(key, ": a whole number (got ", text, ")"));
      }
   }

   RowPart table_;
};

} // namespace

std::unique_ptr<BattlePanel> pockets_panel(BattlePage& page)
{
   return std::make_unique<PocketsPanel>(page);
}

} // namespace jasper::battle_edits::views
