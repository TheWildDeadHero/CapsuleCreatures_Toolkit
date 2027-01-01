/// @file
/// See row_part.h.
#include "battle_panels/row_part.h"

#include <algorithm>
#include <utility>

#include "battle_panels/fields.h"
#include "collections.h"

namespace jasper::battle_edits::views
{

namespace
{

/// The height of a row in lines, and how many rows a table shows with its titles.
constexpr float kRowLines = 1.4f;
constexpr int kFewestRows = 3;
constexpr int kMostRows = 10;

} // namespace

RowPart::RowPart(BattlePanel& panel, std::string key) : panel_(panel), key_(std::move(key))
{
}

std::optional<int> RowPart::picked(int count) const
{
   return count > 0 ? std::optional(std::clamp(row_, 0, count - 1)) : std::nullopt;
}

void RowPart::pick(int row)
{
   row_ = row;
}

Node RowPart::node(Columns columns, Rows rows, const RowActions& actions)
{
   int count = count_of(rows);
   std::optional<int> now = picked(count);

   TableNode table = {};
   table.columns = std::move(columns);
   table.rows = std::move(rows);
   table.selected = now.value_or(-1);
   table.commit = actions.commit;
   table.tick = actions.tick;
   table.select = [this](int row)
   {
      row_ = row;
      panel_.refresh();
   };

   float height = static_cast<float>(std::clamp(count, kFewestRows, kMostRows) + 1) * kRowLines;
   std::vector<Node> parts = {Node{std::move(table)}.with({.key = key_, .height = height})};
   std::vector<Node> made = buttons(now, count, actions);

   if (!made.empty())
   {
      parts.push_back(fields::row(made));
   }

   return nodes::column(std::move(parts)).with({.key = key_ + " rows"});
}

std::vector<Node> RowPart::buttons(std::optional<int> now, int count, const RowActions& actions)
{
   std::vector<Node> made;

   if (actions.add)
   {
      made.push_back(nodes::button(actions.add_text, [this, count, add = actions.add]
      {
         row_ = count;
         add();
      }).with({.key = "add " + key_, .tip = actions.full.value_or(""), .enabled = !actions.full}));
   }

   if (actions.remove)
   {
      made.push_back(nodes::button("Remove", [now, remove = actions.remove] { remove(now.value_or(0)); })
                        .with({.key = "remove " + key_, .enabled = now.has_value()}));
   }

   if (actions.move)
   {
      auto shift = [this, now, move = actions.move](int by)
      {
         int from = now.value_or(0);
         row_ = from + by;
         move(from, by);
      };
      made.push_back(nodes::button("Up", [shift] { shift(-1); })
                        .with({.key = "up " + key_, .enabled = now.value_or(0) > 0}));
      made.push_back(nodes::button("Down", [shift] { shift(1); })
                        .with({.key = "down " + key_, .enabled = now && *now < count - 1}));
   }

   if (actions.more)
   {
      append(made, actions.more(now));
   }

   return made;
}

TableNode::Cell box(bool is_ticked, bool is_fixed)
{
   return {.text = "", .ticked = is_ticked, .is_fixed = is_fixed};
}

TableNode::Cell fixed(const std::string& text, bool is_fixed, const std::string& tip)
{
   return {.text = text, .is_fixed = is_fixed, .tip = tip};
}

TableNode::Cell styled(const std::string& text, TextStyle style, const std::string& tip)
{
   return {.text = text, .style = style, .tip = tip};
}

} // namespace jasper::battle_edits::views
