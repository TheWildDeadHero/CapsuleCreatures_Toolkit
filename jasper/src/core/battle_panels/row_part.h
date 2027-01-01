/// @file
/// A table with a chosen row and the buttons that change its rows.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"

namespace jasper::battle_edits::views
{

/// What can be done with the rows of a table. What is missing leaves its button out.
struct RowActions
{
   std::function<void(int row, int column, const std::string& text)> commit = {};   ///< A cell got a text.
   std::function<void(int row, int column, bool ticked)> tick = {};                 ///< A check box changed.
   std::function<void()> add = {};
   std::string add_text = "Add";
   std::optional<std::string> full = {};   ///< Why no row can be added now.
   std::function<void(int row)> remove = {};
   std::function<void(int row, int by)> move = {};

   /// More controls under the table, for the chosen row.
   std::function<std::vector<Node>(std::optional<int> row)> more = {};
};

/// A table's columns and rows.
using Columns = std::vector<TableNode::Column>;
using Cells = std::vector<TableNode::Cell>;
using Rows = std::vector<Cells>;

class RowPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   /// @param key    the table's key
   RowPart(BattlePanel& panel, std::string key);

   /// The chosen row among some, or nothing when there is none.
   std::optional<int> picked(int count) const;

   void pick(int row);

   Node node(Columns columns, Rows rows, const RowActions& actions = {});

private:
   std::vector<Node> buttons(std::optional<int> now, int count, const RowActions& actions);

   BattlePanel& panel_;
   std::string key_;
   int row_ = 0;
};

/// A check box, and a cell that cannot be changed though its column can.
TableNode::Cell box(bool is_ticked, bool is_fixed = false);
TableNode::Cell fixed(const std::string& text, bool is_fixed = true, const std::string& tip = "");

/// A cell with a text in a style.
TableNode::Cell styled(const std::string& text, TextStyle style, const std::string& tip = "");

} // namespace jasper::battle_edits::views
