/// @file
/// The Categories panel: which stats a move's damage reads.
#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/categories.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "A category's damage attacks with its offense stat against the target's defense stat (a category without them "
   "deals no formula damage). A move names its category (default: the first), or its type decides a damaging move's "
   "category.";
constexpr const char* kModeTip =
   "By type: each type takes its moves' most common damaging category (a damaging move of another one takes its "
   "type's); by move: every move keeps its category";
constexpr const char* kHitTip =
   "A move whose type changes when it is used: the category follows the type it hits with (the structure's "
   "hit_category_by_type; each type starts with its moves' most common damaging category)";

enum Column
{
   kNameColumn = 1,
   kDamagingColumn,
   kOffenseColumn,
   kDefenseColumn,
};

/// The height of a table of types.
constexpr float kRowLines = 1.4f;
constexpr int kMostRows = 10;

/// The ways a move gets its category, as the choice says them.
const std::vector<std::pair<std::string, std::string>>& mode_texts()
{
   static const std::vector<std::pair<std::string, std::string>> kTexts = {
      {categories::kByMove, "the move (each move names its category)"},
      {categories::kByType, "its type (category_by_type)"},
   };
   return kTexts;
}

using SetCategory = std::function<void(const std::string& type, const std::string& category)>;

Node types_table(const std::string& title, const std::vector<TypeCategoryRow>& rows,
                 const std::vector<std::string>& damaging, const SetCategory& set)
{
   TableNode table = {};
   table.columns = {{.title = "Type"}, {.title = "Category", .options = damaging}, {.title = "Damaging moves"}};
   table.rows = mapped(rows, [](const TypeCategoryRow& one)
   {
      return Cells{{one.type}, {one.category.value_or("")}, {std::to_string(one.moves)}};
   });
   table.commit = [set, rows](int row, int, const std::string& text) { set(at(rows, row).type, text); };
   float height = static_cast<float>(std::min(count_of(rows), kMostRows) + 1) * kRowLines;
   return nodes::column({nodes::label(title), Node{std::move(table)}.with({.key = title, .height = height})});
}

class CategoriesPanel : public BattlePanel
{
public:
   explicit CategoriesPanel(BattlePage& page)
      : BattlePanel(page, "categories", "Categories"), categories_(*this, "categories")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<CategoryRow> rows = categories::rows(battle);
      std::vector<std::string> damaging = categories::damaging(battle);
      std::string mode = categories::mode(battle);
      std::vector<std::string> modes = mapped(mode_texts(), [](const auto& one) { return one.first; });
      bool has_hits = categories::hit_table(battle) != nullptr;
      std::optional<Node> types;
      std::optional<Node> hits;

      if (mode == categories::kByType)
      {
         types = types_table("Category by type: a damaging move takes its type's category (a status move still names "
                             "its own)", categories::type_rows(battle), damaging,
                             [this](const std::string& type, const std::string& name)
         {
            edit("Type category", [&] { categories::set_type(project(), type, name); });
         });
      }

      if (has_hits)
      {
         hits = types_table("Hit categories", categories::hit_rows(battle), damaging,
                            [this](const std::string& type, const std::string& name)
         {
            edit("Hit type category", [&] { categories::set_hit_type(project(), type, name); });
         });
      }

      return fields::page({
         fields::note(kNote),
         fields::note_or_error(message(rows.size(), "/", categories::kMost, " categories"),
                               count_of(rows) > categories::kMost),
         table(battle, rows),
         nodes::row({nodes::choice_at("A damaging move's category comes from",
                                      mapped(mode_texts(), [](const auto& one) { return one.second; }),
                                      index_of(modes, mode), [this, modes](int index)
         {
            edit("Category mode", [&] { categories::set_mode(project(), at(modes, index)); });
         }).with({.tip = kModeTip})}),
         types,
         nodes::check("A hit whose type is not its move's own (the move_type point changed it) takes that type's "
                      "category", has_hits, [this](bool is_on)
         {
            edit("Hit categories", [&] { categories::set_hit(project(), is_on); });
         }).with({.tip = kHitTip}),
         hits,
      });
   }

private:
   Node table(const BattleProject& battle, const std::vector<CategoryRow>& rows)
   {
      std::vector<StatRow> given = kept(stats::rows(battle), [](const StatRow& one) { return !one.pool; });
      std::vector<std::string> stats = mapped(given, &StatRow::name);
      std::optional<std::string> first = stats.empty() ? std::nullopt : std::optional(stats.front());
      auto set_damage = [this](const std::string& name, const CategoryStats& wanted)
      {
         edit("Category damage", [&] { categories::set_damage(project(), name, wanted); });
      };

      RowActions actions;
      actions.commit = [this, rows, first, set_damage](int row, int column, const std::string& text)
      {
         const CategoryRow& one = at(rows, row);

         if (column == kNameColumn)
         {
            edit("Rename category", [&]
            {
               battle_entries::rename(project(), battle_kinds::kCategories, one.name, trimmed(text));
            });
         }
         else
         {
            set_damage(one.name, {column == kOffenseColumn ? text : one.offense.value_or(first.value_or("")),
                                  column == kDefenseColumn ? text : one.defense.value_or(first.value_or(""))});
         }
      };
      actions.tick = [rows, first, set_damage](int row, int, bool is_on)
      {
         const CategoryRow& one = at(rows, row);
         set_damage(one.name, is_on ? CategoryStats{one.offense ? one.offense : first,
                                                    one.defense ? one.defense : first}
                                    : CategoryStats{});
      };
      actions.add = [this]
      {
         ask_name("Add category", "", [this](const std::string& name)
         {
            edit("Add category", [&] { categories::add(project(), name); });
         });
      };
      actions.remove = [this, rows](int row)
      {
         edit("Remove category", [&] { categories::remove(project(), at(rows, row).name); });
      };
      actions.move = [this, rows](int row, int by)
      {
         edit("Move category", [&]
         {
            battle_entries::move(project(), battle_kinds::kCategories, at(rows, row).name, by);
         });
      };
      return categories_.node(
         {{.title = "#"}, {.title = "Name", .is_text = true}, {.title = "Damaging"},
          {.title = "Offense", .options = stats}, {.title = "Defense", .options = stats}, {.title = "Moves"},
          {.title = "Self-hit"}},
         mapped(rows, [](const CategoryRow& one)
         {
            return Cells{{std::to_string(one.index)}, {one.name}, box(one.is_damaging),
                         fixed(one.offense.value_or(""), !one.is_damaging),
                         fixed(one.defense.value_or(""), !one.is_damaging), {std::to_string(one.moves)},
                         {one.is_self_hit ? "yes" : ""}};
         }), actions);
   }

   RowPart categories_;
};

} // namespace

std::unique_ptr<BattlePanel> categories_panel(BattlePage& page)
{
   return std::make_unique<CategoriesPanel>(page);
}

} // namespace jasper::battle_edits::views
