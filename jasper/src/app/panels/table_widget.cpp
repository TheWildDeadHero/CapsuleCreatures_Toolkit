/// @file
/// See table_widget.h.
#include "panels/table_widget.h"

#include <algorithm>
#include <cmath>

#include <ControlLook.h>
#include <MenuItem.h>
#include <MessageFilter.h>
#include <PopUpMenu.h>
#include <ScrollBar.h>
#include <ScrollView.h>
#include <Window.h>

namespace jasper::app
{

namespace
{

constexpr uint32 kEntered = 'jEnt';
constexpr uint32 kDropped = 'jDrp';

/// Room beside a cell's text, and the part of a line's height a row has.
constexpr float kPadding = 6;
constexpr float kRowLines = 1.35f;

/// The side of a check box, in lines.
constexpr float kBoxLines = 0.8f;

/// Widest column that fits its texts, in characters.
constexpr float kWidestColumn = 44;

constexpr float kSmallestRows = 3;
constexpr float kSmallestWidth = 20;

/// Shares of the colors in mixes: the line under a row, a muted text.
constexpr uint8 kLineShare = 40;
constexpr uint8 kMutedShare = 110;

/// What is mixed into a cell that stands out.
constexpr uint8 kMarkShare = 110;
constexpr rgb_color kMarkColor = {255, 210, 40, 255};

void prepare_font(BView& view, TextStyle style)
{
   view.SetFont(style == TextStyle::Heading ? be_bold_font : style == TextStyle::Mono ? be_fixed_font : be_plain_font);
}

float baseline_in(const BView& view, BRect frame)
{
   font_height height;
   view.GetFontHeight(&height);
   return middle(frame.top, frame.bottom + height.ascent - height.descent);
}

rgb_color solid(Rgb color)
{
   constexpr uint8 kSolid = 255;
   return {color.r, color.g, color.b, kSolid};
}

/// A box over a cell: Escape gives up.
class CellFilter : public BMessageFilter
{
public:
   explicit CellFilter(BHandler* table) : BMessageFilter(B_KEY_DOWN), table_(table)
   {
   }

   filter_result Filter(BMessage* message, BHandler**) override
   {
      if (message->GetInt8("byte", 0) != B_ESCAPE)
      {
         return B_DISPATCH_MESSAGE;
      }

      BMessenger(table_).SendMessage(kDropped);
      return B_SKIP_MESSAGE;
   }

private:
   BHandler* table_;
};

} // namespace

// -- titles -----------------------------------------------------------------------------------------------------------

TableHeader::TableHeader(const TableWidget& table) :
   BView("titles", B_WILL_DRAW | B_FULL_UPDATE_ON_RESIZE), table_(table)
{
   SetExplicitMinSize(BSize(0, table.row_height()));
   SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, table.row_height()));
}

void TableHeader::Draw(BRect update)
{
   rgb_color base = ui_color(B_PANEL_BACKGROUND_COLOR);
   BRect frame = Bounds();
   be_control_look->DrawButtonBackground(this, frame, update, base);
   SetFont(be_bold_font);
   SetHighColor(ui_color(B_PANEL_TEXT_COLOR));
   SetDrawingMode(B_OP_OVER);

   for (size_t i = 0; i < table_.table().columns.size(); i++)
   {
      BRect column = table_.column_frame(i);
      BString title(table_.table().columns[i].title.c_str());
      TruncateString(&title, B_TRUNCATE_END, column.Width() - kPadding);
      DrawString(title, BPoint(column.left + kPadding, baseline_in(*this, frame)));
   }

   SetDrawingMode(B_OP_COPY);
}

bool TableHeader::GetToolTipAt(BPoint where, BToolTip** tip)
{
   int column = table_.column_at(where.x);
   std::string text = column >= 0 ? table_.table().columns[static_cast<size_t>(column)].tip : "";

   if (text.empty())
   {
      return false;
   }

   SetToolTip(text.c_str());
   *tip = ToolTip();
   return true;
}

// -- cells ------------------------------------------------------------------------------------------------------------

TableCells::TableCells(TableWidget& table, BView& header) :
   BView("cells", B_WILL_DRAW | B_FRAME_EVENTS | B_NAVIGABLE | B_FULL_UPDATE_ON_RESIZE | B_SUPPORTS_LAYOUT),
   table_(table), header_(header)
{
   SetViewUIColor(B_LIST_BACKGROUND_COLOR);
}

BSize TableCells::MinSize()
{
   return BSize(character_width(kSmallestWidth), table_.row_height() * kSmallestRows);
}

BSize TableCells::MaxSize()
{
   return BSize(B_SIZE_UNLIMITED, B_SIZE_UNLIMITED);
}

void TableCells::Draw(BRect update)
{
   const TableNode& table = table_.table();
   rgb_color back = ui_color(B_LIST_BACKGROUND_COLOR);
   rgb_color line = mix_color(back, ui_color(B_LIST_ITEM_TEXT_COLOR), kLineShare);
   int first = std::max(0, static_cast<int>(update.top / table_.row_height()));

   for (int row = first; row < static_cast<int>(table.rows.size()); row++)
   {
      BRect frame(0, table_.cell_frame(row, 0).top, std::max(Bounds().right, table_.content_size().width),
                  table_.cell_frame(row, 0).bottom);

      if (frame.top > update.bottom)
      {
         break;
      }

      bool is_chosen = row == table.selected;
      rgb_color row_back = is_chosen ? ui_color(B_LIST_SELECTED_BACKGROUND_COLOR) : back;
      rgb_color front = ui_color(is_chosen ? B_LIST_SELECTED_ITEM_TEXT_COLOR : B_LIST_ITEM_TEXT_COLOR);
      SetHighColor(row_back);
      FillRect(frame);
      SetHighColor(line);
      StrokeLine(frame.LeftBottom(), frame.RightBottom());
      SetLowColor(row_back);

      const std::vector<TableNode::Cell>& cells = table.rows[static_cast<size_t>(row)];

      for (size_t i = 0; i < std::min(cells.size(), table.columns.size()); i++)
      {
         BRect cell = table_.cell_frame(row, i);
         rgb_color cell_back = is_chosen             ? row_back
                               : cells[i].back      ? solid(*cells[i].back)
                               : cells[i].is_marked ? mix_color(row_back, kMarkColor, kMarkShare)
                               : cells[i].is_fixed  ? line
                                                    : row_back;

         if (cells[i].ticked)
         {
            draw_box(cell, cells[i], row_back);
            continue;
         }

         if (cell_back != row_back)
         {
            BRect inside = cell;
            inside.bottom--;
            SetHighColor(cell_back);
            FillRect(inside);
         }

         SetLowColor(cell_back);

         BString text(cells[i].text.c_str());
         prepare_font(*this, cells[i].style);
         TruncateString(&text, B_TRUNCATE_END, cell.Width() - kPadding);
         SetHighColor(cells[i].style == TextStyle::Error     ? ui_color(B_FAILURE_COLOR)
                      : cells[i].style == TextStyle::Warning ? kWarningColor
                      : cells[i].style == TextStyle::Muted   ? mix_color(row_back, front, kMutedShare)
                                                             : front);
         DrawString(text, BPoint(cell.left + kPadding, baseline_in(*this, cell)));
      }
   }

   if (IsFocus() && Window()->IsActive() && table.selected >= 0)
   {
      BRect frame = table_.cell_frame(table.selected, 0);
      frame.right = Bounds().right;
      SetHighColor(ui_color(B_KEYBOARD_NAVIGATION_COLOR));
      StrokeRect(frame);
   }
}

void TableCells::draw_box(BRect cell, const TableNode::Cell& content, rgb_color back)
{
   float side = std::ceil(line_height(kBoxLines));
   BPoint corner(cell.left + kPadding, std::round(middle(cell.top, cell.bottom - side)));
   BRect box(corner, corner + BPoint(side, side));
   uint32 flags = (*content.ticked ? BControlLook::B_ACTIVATED : 0) |
                  (content.is_fixed ? BControlLook::B_DISABLED : 0);
   be_control_look->DrawCheckBox(this, box, box, back, flags);
}

void TableCells::MouseDown(BPoint where)
{
   MakeFocus(true);
   int row = table_.row_at(where.y);

   // A box needs no chosen row.
   if (table_.press(row, table_.column_at(where.x)) || table_.tick(row, table_.column_at(where.x)))
   {
      return;
   }

   if (row < 0)
   {
      return;
   }

   int32 clicks = 1;
   Window()->CurrentMessage()->FindInt32("clicks", &clicks);

   if (row != table_.table().selected)
   {
      table_.choose(row);
   }
   else if (!table_.change(row, table_.column_at(where.x)) && clicks > 1)
   {
      table_.activate(row);
   }
}

void TableCells::KeyDown(const char* bytes, int32 count)
{
   int rows = static_cast<int>(table_.table().rows.size());
   int row = table_.table().selected;

   switch (bytes[0])
   {
   case B_UP_ARROW:
      table_.choose(std::max(0, row - 1));
      break;

   case B_DOWN_ARROW:
      table_.choose(std::min(rows - 1, row + 1));
      break;

   case B_SPACE:
      for (int i = 0; i < static_cast<int>(table_.table().columns.size()); i++)
      {
         if (table_.tick(row, i))
         {
            break;
         }
      }
      break;

   case B_ENTER:
   {
      for (int i = 0; row >= 0 && i < static_cast<int>(table_.table().columns.size()); i++)
      {
         if (table_.change(row, i))
         {
            return;
         }
      }

      table_.activate(row);
      break;
   }

   default:
      BView::KeyDown(bytes, count);
      break;
   }
}

void TableCells::MakeFocus(bool is_focus)
{
   BView::MakeFocus(is_focus);
   Invalidate();
}

void TableCells::FrameResized(float, float)
{
   table_.measure();
   update_bars();
}

bool TableCells::GetToolTipAt(BPoint where, BToolTip** tip)
{
   int row = table_.row_at(where.y);
   int column = table_.column_at(where.x);

   if (row >= 0 && column >= 0)
   {
      const std::vector<TableNode::Cell>& cells = table_.table().rows[static_cast<size_t>(row)];

      if (static_cast<size_t>(column) < cells.size() && !cells[static_cast<size_t>(column)].tip.empty())
      {
         // The one before goes when the next takes its place.
         SetToolTip(cells[static_cast<size_t>(column)].tip.c_str());
         *tip = ToolTip();
         return true;
      }
   }

   return false;
}

void TableCells::ScrollTo(BPoint where)
{
   BView::ScrollTo(where);
   header_.ScrollTo(BPoint(where.x, 0));
}

void TableCells::update_bars()
{
   BSize size = table_.content_size();
   auto fit = [](BScrollBar* bar, float content, float room, float step)
   {
      if (bar != nullptr)
      {
         bar->SetRange(0, std::max(0.0f, content - room));
         bar->SetProportion(content > 0 ? std::min(1.0f, room / content) : 1);
         bar->SetSteps(step, room);
      }
   };
   fit(ScrollBar(B_HORIZONTAL), size.width, Bounds().Width(), character_width(1));
   fit(ScrollBar(B_VERTICAL), size.height, Bounds().Height(), table_.row_height());
}

// -- the widget -------------------------------------------------------------------------------------------------------

TableWidget::TableWidget(const Dispatch& dispatch) :
   BGroupView(B_VERTICAL, 0), Widget(dispatch), header_(new TableHeader(*this)), cells_(new TableCells(*this, *header_))
{
   AddChild(header_);
   AddChild(new BScrollView("table scroller", cells_, 0, true, true));
}

BView* TableWidget::view()
{
   return this;
}

const TableNode& TableWidget::table() const
{
   return shown_;
}

float TableWidget::row_height() const
{
   return std::ceil(line_height(kRowLines));
}

BRect TableWidget::column_frame(size_t column) const
{
   float left = 0;

   for (size_t i = 0; i < column; i++)
   {
      left += widths_.at(i);
   }

   return BRect(left, 0, left + widths_.at(column) - 1, row_height() - 1);
}

BRect TableWidget::cell_frame(int row, size_t column) const
{
   return column_frame(column).OffsetByCopy(0, row_height() * static_cast<float>(row));
}

BSize TableWidget::content_size() const
{
   float width = 0;

   for (float column : widths_)
   {
      width += column;
   }

   return BSize(width - 1, row_height() * static_cast<float>(shown_.rows.size()) - 1);
}

int TableWidget::row_at(float y) const
{
   int row = static_cast<int>(y / row_height());
   return y >= 0 && row < static_cast<int>(shown_.rows.size()) ? row : -1;
}

int TableWidget::column_at(float x) const
{
   for (size_t i = 0; i < widths_.size(); i++)
   {
      if (x >= column_frame(i).left && x <= column_frame(i).right)
      {
         return static_cast<int>(i);
      }
   }

   return -1;
}

void TableWidget::measure()
{
   widths_.clear();
   float sum = 0;

   for (size_t i = 0; i < shown_.columns.size(); i++)
   {
      const TableNode::Column& column = shown_.columns[i];
      float width = be_bold_font->StringWidth(column.title.c_str());

      for (const std::vector<TableNode::Cell>& row : shown_.rows)
      {
         width = i < row.size() ? std::max(width, be_plain_font->StringWidth(row[i].text.c_str())) : width;
      }

      width = column.width > 0 ? character_width(column.width) : std::min(width, character_width(kWidestColumn));
      widths_.push_back(std::ceil(width) + kPadding + kPadding);
      sum += widths_.back();
   }

   if (!widths_.empty())
   {
      widths_.back() += std::max(0.0f, cells_->Bounds().Width() - sum);
   }

   header_->Invalidate();
   cells_->Invalidate();
}

void TableWidget::show_row(int row)
{
   if (row < 0 || row >= static_cast<int>(shown_.rows.size()))
   {
      return;
   }

   BRect frame = cell_frame(row, 0);

   if (frame.top < cells_->Bounds().top || frame.bottom > cells_->Bounds().bottom)
   {
      float top = frame.top < cells_->Bounds().top ? frame.top : frame.bottom - cells_->Bounds().Height();
      cells_->ScrollTo(BPoint(cells_->Bounds().left, top));
   }
}

void TableWidget::choose(int row)
{
   end_text(true);

   if (row != shown_.selected && row >= 0 && is_enabled_)
   {
      shown_.selected = row;
      cells_->Invalidate();
      show_row(row);

      if (shown_.select)
      {
         dispatch([select = shown_.select, row] { select(row); });
      }
   }
}

bool TableWidget::change(int row, int column)
{
   if (row < 0 || column < 0 || !is_enabled_)
   {
      return false;
   }

   const TableNode::Column& kind = shown_.columns[static_cast<size_t>(column)];
   const std::vector<TableNode::Cell>& cells = shown_.rows[static_cast<size_t>(row)];

   if (static_cast<size_t>(column) < cells.size() && cells[static_cast<size_t>(column)].is_fixed)
   {
      return false;
   }

   if (!kind.options.empty())
   {
      choose_text(row, column);
      return true;
   }

   if (kind.is_text)
   {
      start_text(row, column);
      return true;
   }

   return false;
}

bool TableWidget::tick(int row, int column)
{
   if (row < 0 || column < 0 || !is_enabled_ || !shown_.tick)
   {
      return false;
   }

   const std::vector<TableNode::Cell>& cells = shown_.rows[static_cast<size_t>(row)];
   const TableNode::Cell* cell = static_cast<size_t>(column) < cells.size() ? &cells[static_cast<size_t>(column)]
                                                                           : nullptr;

   if (cell == nullptr || !cell->ticked || cell->is_fixed)
   {
      return false;
   }

   choose(row);
   dispatch([tick = shown_.tick, row, column, value = !*cell->ticked] { tick(row, column, value); });
   return true;
}

bool TableWidget::press(int row, int column)
{
   if (!shown_.press || !is_enabled_)
   {
      return false;
   }

   if (row >= 0 && column >= 0)
   {
      dispatch([press = shown_.press, row, column] { press(row, column); });
   }

   return true;
}

void TableWidget::activate(int row)
{
   if (row >= 0 && shown_.activate && is_enabled_)
   {
      dispatch([activate = shown_.activate, row] { activate(row); });
   }
}

void TableWidget::choose_text(int row, int column)
{
   const std::string& now = shown_.rows[static_cast<size_t>(row)][static_cast<size_t>(column)].text;
   BPopUpMenu menu("choices", false, false);

   for (const std::string& option : shown_.columns[static_cast<size_t>(column)].options)
   {
      auto* item = new BMenuItem(option.c_str(), nullptr);
      item->SetMarked(option == now);
      menu.AddItem(item);
   }

   BPoint corner = cells_->ConvertToScreen(cell_frame(row, static_cast<size_t>(column)).LeftBottom());

   if (BMenuItem* chosen = menu.Go(corner); chosen != nullptr && now != chosen->Label())
   {
      std::string text = chosen->Label();
      dispatch([commit = shown_.commit, row, column, text] { commit(row, column, text); });
   }
}

void TableWidget::start_text(int row, int column)
{
   end_text(true);
   box_row_ = row;
   box_column_ = column;
   box_ = new BTextControl(cell_frame(row, static_cast<size_t>(column)), "cell", nullptr,
                           shown_.rows[static_cast<size_t>(row)][static_cast<size_t>(column)].text.c_str(),
                           new BMessage(kEntered));
   cells_->AddChild(box_);
   box_->SetTarget(this);
   box_->TextView()->AddFilter(new CellFilter(this));
   box_->MakeFocus(true);
   box_->TextView()->SelectAll();
}

void TableWidget::end_text(bool is_taken)
{
   if (box_ == nullptr)
   {
      return;
   }

   std::string text = box_->Text();
   BTextControl* box = std::exchange(box_, nullptr);
   box->RemoveSelf();
   delete box;
   cells_->MakeFocus(true);

   if (is_taken && text != shown_.rows[static_cast<size_t>(box_row_)][static_cast<size_t>(box_column_)].text)
   {
      dispatch([commit = shown_.commit, row = box_row_, column = box_column_, text] { commit(row, column, text); });
   }
}

void TableWidget::commit()
{
   end_text(true);
}

void TableWidget::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kEntered:
      end_text(true);
      break;

   case kDropped:
      end_text(false);
      break;

   default:
      BGroupView::MessageReceived(message);
      break;
   }
}

void TableWidget::show_node(const Node& node)
{
   end_text(false);
   int before = shown_.selected;
   shown_ = std::get<TableNode>(node.kind);
   measure();
   cells_->update_bars();

   if (shown_.selected != before)
   {
      show_row(shown_.selected);
   }
}

void TableWidget::enable(bool is_enabled)
{
   is_enabled_ = is_enabled;
}

} // namespace jasper::app
