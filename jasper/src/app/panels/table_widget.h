/// @file
/// The widget of a table: rows of cells, of which some take a text or one of some texts in place.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include <GroupView.h>
#include <TextControl.h>

#include "panels/widget.h"

namespace jasper::app
{

class TableWidget;

/// The titles above the columns.
class TableHeader : public BView
{
public:
   explicit TableHeader(const TableWidget& table);

   void Draw(BRect update) override;
   bool GetToolTipAt(BPoint where, BToolTip** tip) override;

private:
   const TableWidget& table_;
};

/// The cells. A click chooses a row; a click on a cell of the chosen row that takes input, or Enter, changes it.
class TableCells : public BView
{
public:
   TableCells(TableWidget& table, BView& header);

   void Draw(BRect update) override;
   void MouseDown(BPoint where) override;
   void KeyDown(const char* bytes, int32 count) override;
   void MakeFocus(bool is_focus) override;
   void FrameResized(float width, float height) override;
   bool GetToolTipAt(BPoint where, BToolTip** tip) override;
   void ScrollTo(BPoint where) override;
   BSize MinSize() override;
   BSize MaxSize() override;
   using BView::ScrollTo;

   /// Fits the scroll bars to the rows.
   void update_bars();

private:
   void draw_box(BRect cell, const TableNode::Cell& content, rgb_color back);

   TableWidget& table_;
   BView& header_;
};

class TableWidget : public BGroupView, public Widget
{
public:
   explicit TableWidget(const Dispatch& dispatch);

   BView* view() override;
   void MessageReceived(BMessage* message) override;
   void commit() override;

   const TableNode& table() const;

   /// Where a column starts and ends.
   BRect column_frame(size_t column) const;
   BRect cell_frame(int row, size_t column) const;
   float row_height() const;

   /// The size of all cells.
   BSize content_size() const;

   /// The row at a place, or -1.
   int row_at(float y) const;

   /// The column at a place, or -1.
   int column_at(float x) const;

   void choose(int row);

   /// Changes a cell in place, when it takes input.
   /// @return whether it does
   bool change(int row, int column);

   /// Changes the check box of a cell, when it has one that can change.
   /// @return whether it does
   bool tick(int row, int column);
   void activate(int row);

   /// Hands a click on a cell to a table that takes them.
   /// @return whether it does
   bool press(int row, int column);

   /// Makes the last column fill the width.
   void measure();

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   /// Scrolls until a row is in view.
   void show_row(int row);
   void start_text(int row, int column);
   void end_text(bool is_taken);
   void choose_text(int row, int column);

   TableHeader* header_;
   TableCells* cells_;
   TableNode shown_;
   std::vector<float> widths_;
   bool is_enabled_ = true;

   /// The box over the cell being changed, or null.
   BTextControl* box_ = nullptr;
   int box_row_ = 0;
   int box_column_ = 0;
};

} // namespace jasper::app
