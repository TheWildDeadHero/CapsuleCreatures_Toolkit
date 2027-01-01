/// @file
/// See border_view.h.
#include "maps/border_view.h"

#include <algorithm>
#include <cmath>

#include <Window.h>

#include "drawing/map_scene.h"
#include "maps/image_bitmap.h"
#include "worlds/map_border.h"

namespace jasper::app
{

namespace
{

/// Screen pixels per cell.
constexpr int kCellSize = map_picture::kMetatile + map_picture::kMetatile;

} // namespace

BorderView::BorderView() : BView("border", B_WILL_DRAW)
{
   SetViewColor(to_native(view_colors::kBackground));
   show(nullptr);
}

void BorderView::show(MapSession* session)
{
   session_ = session;
   const json::Object* map = session != nullptr ? session->map() : nullptr;
   area_ = map != nullptr ? MapBorder::of(*map).area() : CellArea{0, 0, 1, 1};

   // One more pixel for the grid's last line; a size counts from 0.
   SetExplicitSize(BSize(area_.w * kCellSize, area_.h * kCellSize));
   Invalidate();
}

std::optional<Cell> BorderView::cell_at(BPoint where) const
{
   Cell cell = {static_cast<int>(std::floor(where.x / kCellSize)), static_cast<int>(std::floor(where.y / kCellSize))};
   bool is_inside = session_ != nullptr && session_->map() != nullptr && area_.contains(cell);
   return is_inside ? std::optional(cell) : std::nullopt;
}

void BorderView::MouseDown(BPoint where)
{
   std::optional<Cell> cell = cell_at(where);

   if (!cell)
   {
      return;
   }

   int32 buttons = Window()->CurrentMessage()->GetInt32("buttons", 0);

   if ((buttons & B_SECONDARY_MOUSE_BUTTON) != 0 || session_->tool() == MapTool::Pick)
   {
      session_->pick_border(*cell);
   }
   else if (session_->tool() == MapTool::Fill)
   {
      session_->paint_border(area_.cells());
   }
   else
   {
      drag_ = {*cell};
      SetMouseEventMask(B_POINTER_EVENTS, B_LOCK_WINDOW_FOCUS);
      Invalidate();
   }
}

void BorderView::MouseMoved(BPoint where, uint32, const BMessage*)
{
   std::optional<Cell> cell = cell_at(where);

   if (!drag_.empty() && cell && std::find(drag_.begin(), drag_.end(), *cell) == drag_.end())
   {
      drag_.push_back(*cell);
      Invalidate();
   }
}

void BorderView::MouseUp(BPoint)
{
   std::vector<Cell> cells;
   std::swap(cells, drag_);

   if (!cells.empty() && session_ != nullptr)
   {
      session_->paint_border(cells);
   }
}

void BorderView::Draw(BRect)
{
   if (session_ == nullptr || session_->map() == nullptr)
   {
      return;
   }

   std::unique_ptr<BBitmap> picture = to_bitmap(map_scene::render_border(*session_, drag_));

   if (picture == nullptr)
   {
      return;
   }

   int right = area_.w * kCellSize;
   int bottom = area_.h * kCellSize;
   SetDrawingMode(B_OP_COPY);
   DrawBitmap(picture.get(), picture->Bounds(), BRect(0, 0, right - 1, bottom - 1));

   SetDrawingMode(B_OP_ALPHA);
   SetBlendingMode(B_CONSTANT_ALPHA, B_ALPHA_OVERLAY);
   SetHighColor(to_native(view_colors::kGrid));

   for (int x = 0; x <= right; x += kCellSize)
   {
      StrokeLine(BPoint(x, 0), BPoint(x, bottom));
   }

   for (int y = 0; y <= bottom; y += kCellSize)
   {
      StrokeLine(BPoint(0, y), BPoint(right, y));
   }
}

} // namespace jasper::app
