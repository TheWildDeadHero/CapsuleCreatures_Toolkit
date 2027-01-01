/// @file
/// See map_canvas.h.
#include "maps/map_canvas.h"

#include <algorithm>
#include <cmath>

#include <Font.h>
#include <ScrollBar.h>
#include <Window.h>

#include "drawing/map_scene.h"
#include "maps/image_bitmap.h"
#include "worlds/map_cells.h"

namespace jasper::app
{

namespace
{

constexpr int kPercent = 100;

/// Share of the view that lies before its middle.
constexpr float kMiddle = 0.5f;

/// Unpainted cells shown around the map, on each side.
constexpr int kMargin = 4;

/// Cells shown of a map without chunks, on each side.
constexpr int kEmptySize = 16;

/// Smallest cell that still gets the cell grid.
constexpr float kSmallestGridCell = 16;

/// Pixels of the frame around the cells under the mouse.
constexpr float kFrameWidth = 2;

constexpr float kTextInset = 2;

/// Size of the attributes' text, compared with the system's plain font.
constexpr float kTextScale = 0.9f;

/// Cells one step of a scroll bar moves.
constexpr float kScrollCells = 2;

constexpr CellArea kEmptyArea = {0, 0, kEmptySize, kEmptySize};

CellArea single(Cell cell)
{
   return {cell.x, cell.y, 1, 1};
}

/// The buttons held down, from the message a view is handling.
int32 pressed_buttons(const BView& view)
{
   BMessage* message = view.Window()->CurrentMessage();
   return message != nullptr ? message->GetInt32("buttons", 0) : 0;
}

/// Whether a click means the right button: with a one-button mouse, Control stands for it.
bool is_secondary(int32 buttons)
{
   return (buttons & B_SECONDARY_MOUSE_BUTTON) != 0 || (modifiers() & B_CONTROL_KEY) != 0;
}

} // namespace

MapCanvas::MapCanvas() :
   BView("map canvas", B_WILL_DRAW | B_FRAME_EVENTS | B_NAVIGABLE), area_(kEmptyArea)
{
   SetViewColor(to_native(view_colors::kBackground));
   BFont font(be_plain_font);
   font.SetSize(be_plain_font->Size() * kTextScale);
   SetFont(&font);
   SetExplicitMinSize(BSize(0, 0));
}

void MapCanvas::show(MapSession* session)
{
   session_ = session;
   CellArea old = area_;
   const json::Object* map = session != nullptr ? session->map() : nullptr;
   std::optional<CellArea> bounds = map != nullptr ? map_cells::bounds(*map) : std::nullopt;
   area_ = bounds ? CellArea{bounds->x - kMargin, bounds->y - kMargin, bounds->w + kMargin + kMargin,
                             bounds->h + kMargin + kMargin}
                  : kEmptyArea;
   std::optional<std::string> name = session != nullptr ? session->map_name() : std::nullopt;
   bool is_same_map = shown_map_ == name;
   update_scroll_bars();

   if (!is_same_map)
   {
      drop_stroke();
      scroll_to(B_ORIGIN);
   }
   else if (old.x != area_.x || old.y != area_.y)
   {
      // A chunk added left of or above the view must not move the map under the mouse.
      scroll_to(Bounds().LeftTop() + BPoint((old.x - area_.x) * cell_size(), (old.y - area_.y) * cell_size()));
   }

   shown_map_ = name;
   Invalidate();
}

void MapCanvas::refresh_hover()
{
   Invalidate();
}

size_t MapCanvas::zoom() const
{
   return zoom_;
}

void MapCanvas::set_zoom(size_t step)
{
   if (step == zoom_ || step >= kZoomLevels.size())
   {
      return;
   }

   float scale = static_cast<float>(kZoomLevels[step]) / kZoomLevels[zoom_];
   BPoint half(Bounds().Width() * kMiddle, Bounds().Height() * kMiddle);
   BPoint middle = Bounds().LeftTop() + half;
   zoom_ = step;
   update_scroll_bars();
   scroll_to(BPoint(middle.x * scale - half.x, middle.y * scale - half.y));
   Invalidate();
}

void MapCanvas::show_grid(bool shown)
{
   is_grid_shown_ = shown;
   Invalidate();
}

// -- where things are -------------------------------------------------------------------------------------------------

float MapCanvas::cell_size() const
{
   return static_cast<float>(map_picture::kMetatile * kZoomLevels[zoom_]) / kPercent;
}

BRect MapCanvas::rect_of(const CellArea& cells) const
{
   float size = cell_size();
   float left = (cells.x - area_.x) * size;
   float top = (cells.y - area_.y) * size;

   // Haiku's rectangles include their last pixel.
   return BRect(left, top, left + cells.w * size - 1, top + cells.h * size - 1);
}

Cell MapCanvas::cell_at(BPoint where) const
{
   return {area_.x + static_cast<int>(std::floor(where.x / cell_size())),
           area_.y + static_cast<int>(std::floor(where.y / cell_size()))};
}

CellArea MapCanvas::cells_in(BRect rect) const
{
   CellArea touched = CellArea::between(cell_at(rect.LeftTop()), cell_at(rect.RightBottom()));
   int x = std::max(touched.x, area_.x);
   int y = std::max(touched.y, area_.y);
   int right = std::min(touched.x + touched.w, area_.x + area_.w);
   int bottom = std::min(touched.y + touched.h, area_.y + area_.h);
   return {x, y, std::max(0, right - x), std::max(0, bottom - y)};
}

CellArea MapCanvas::hover_area(Cell cell) const
{
   const Stamp* stamp = session_ != nullptr ? session_->active_stamp() : nullptr;
   return stamp != nullptr && session_->tool() == MapTool::Paint ? CellArea{cell.x, cell.y, stamp->w(), stamp->h()}
                                                                 : single(cell);
}

void MapCanvas::scroll_to(BPoint corner)
{
   BRect view = Bounds();
   float most_x = std::max(0.0f, area_.w * cell_size() - (view.Width() + 1));
   float most_y = std::max(0.0f, area_.h * cell_size() - (view.Height() + 1));
   ScrollTo(BPoint(std::round(std::clamp(corner.x, 0.0f, most_x)), std::round(std::clamp(corner.y, 0.0f, most_y))));
}

void MapCanvas::update_scroll_bars()
{
   auto update = [this](orientation direction, float whole, float shown)
   {
      if (BScrollBar* bar = ScrollBar(direction))
      {
         bar->SetRange(0, std::max(0.0f, whole - shown));
         bar->SetProportion(std::min(1.0f, shown / whole));
         bar->SetSteps(kScrollCells * cell_size(), std::max(cell_size(), shown - cell_size()));
      }
   };

   update(B_HORIZONTAL, area_.w * cell_size(), Bounds().Width() + 1);
   update(B_VERTICAL, area_.h * cell_size(), Bounds().Height() + 1);
}

void MapCanvas::FrameResized(float, float)
{
   update_scroll_bars();
}

// -- mouse and keys ---------------------------------------------------------------------------------------------------

void MapCanvas::MouseDown(BPoint where)
{
   MakeFocus();

   if (session_ == nullptr || session_->map() == nullptr || stroke_)
   {
      return;
   }

   int32 buttons = pressed_buttons(*this);
   bool picks = is_secondary(buttons);

   if (!picks && (buttons & B_PRIMARY_MOUSE_BUTTON) == 0)
   {
      return;
   }

   Cell cell = cell_at(where);

   if (!picks && session_->takes_clicks())
   {
      session_->apply({cell});
      return;
   }

   is_picking_ = picks;
   stroke_.emplace(cell, picks || session_->covers_rectangle((modifiers() & B_SHIFT_KEY) != 0));

   // The stroke goes on outside the view, until the button is up.
   SetMouseEventMask(B_POINTER_EVENTS, B_LOCK_WINDOW_FOCUS | B_NO_POINTER_HISTORY);
   Invalidate();
}

void MapCanvas::MouseMoved(BPoint where, uint32 transit, const BMessage*)
{
   if (transit == B_EXITED_VIEW || (transit == B_OUTSIDE_VIEW && !stroke_))
   {
      set_hover(std::nullopt);
   }

   if (transit == B_EXITED_VIEW || transit == B_OUTSIDE_VIEW)
   {
      if (!stroke_)
      {
         return;
      }
   }

   Cell cell = cell_at(where);

   if (hover_ == cell)
   {
      return;
   }

   set_hover(cell);

   if (stroke_)
   {
      stroke_->extend(cell);
      Invalidate();
   }
}

void MapCanvas::MouseUp(BPoint)
{
   if (!stroke_)
   {
      return;
   }

   MapStroke done = *stroke_;
   stroke_.reset();
   Invalidate();

   if (session_ == nullptr)
   {
      return;
   }

   if (is_picking_)
   {
      session_->pick(done.area());
   }
   else
   {
      session_->apply(done.cells());
   }
}

void MapCanvas::KeyDown(const char* bytes, int32 count)
{
   if (bytes[0] == B_ESCAPE && stroke_)
   {
      drop_stroke();
      return;
   }

   BView::KeyDown(bytes, count);
}

void MapCanvas::MessageReceived(BMessage* message)
{
   // The wheel scrolls; with Control or the shortcut key it zooms.
   if (message->what != B_MOUSE_WHEEL_CHANGED || (modifiers() & (B_CONTROL_KEY | B_COMMAND_KEY)) == 0)
   {
      BView::MessageReceived(message);
      return;
   }

   float turned = message->GetFloat("be:wheel_delta_y", 0);

   if (turned < 0)
   {
      set_zoom(zoom_ + 1);
   }
   else if (turned > 0 && zoom_ > 0)
   {
      set_zoom(zoom_ - 1);
   }

   if (zoomed)
   {
      zoomed();
   }
}

void MapCanvas::drop_stroke()
{
   if (stroke_)
   {
      stroke_.reset();
      Invalidate();
   }
}

void MapCanvas::set_hover(std::optional<Cell> cell)
{
   for (const std::optional<Cell>& changed : {hover_, cell})
   {
      if (changed)
      {
         // The frame reaches past its cells.
         BRect rect = rect_of(hover_area(*changed));
         rect.InsetBy(-kFrameWidth, -kFrameWidth);
         Invalidate(rect);
      }
   }

   hover_ = cell;

   if (hovered)
   {
      hovered(cell);
   }
}

// -- drawing ----------------------------------------------------------------------------------------------------------

void MapCanvas::Draw(BRect update)
{
   if (session_ == nullptr || session_->map() == nullptr)
   {
      return;
   }

   CellArea visible = cells_in(update);

   if (visible.w == 0 || visible.h == 0)
   {
      return;
   }

   MapOverlay overlay;

   if (stroke_ && !is_picking_)
   {
      overlay.stroke = session_->footprint(stroke_->cells());
   }
   else if (!stroke_ && hover_)
   {
      overlay.stamp_corner = hover_;
   }

   std::unique_ptr<BBitmap> picture = to_bitmap(map_scene::render_map(*session_, visible, overlay));

   if (picture == nullptr)
   {
      return;
   }

   SetDrawingMode(B_OP_COPY);
   DrawBitmap(picture.get(), picture->Bounds(), rect_of(visible));

   SetDrawingMode(B_OP_ALPHA);
   SetBlendingMode(B_CONSTANT_ALPHA, B_ALPHA_OVERLAY);

   draw_texts(visible);
   draw_lines(visible);

   if (stroke_ && is_picking_)
   {
      SetHighColor(to_native(view_colors::kPickArea));
      draw_frame(rect_of(stroke_->area()));
   }
   else if (!stroke_ && hover_)
   {
      SetHighColor(to_native(view_colors::kHover));
      draw_frame(rect_of(hover_area(*hover_)));
   }
}

void MapCanvas::draw_texts(const CellArea& visible)
{
   font_height height;
   GetFontHeight(&height);

   for (const auto& [cell, text] : texts_of(visible))
   {
      BPoint at = rect_of(single(cell)).LeftTop() + BPoint(kTextInset, std::ceil(height.ascent));

      // A shadow one pixel off keeps the text readable on every color.
      SetHighColor(to_native(view_colors::kTextShade));
      DrawString(text.c_str(), at + BPoint(1, 1));
      SetHighColor(to_native(view_colors::kText));
      DrawString(text.c_str(), at);
   }
}

std::vector<std::pair<Cell, std::string>> MapCanvas::texts_of(const CellArea& visible) const
{
   std::vector<std::pair<Cell, std::string>> texts;

   auto add = [&](Cell cell, const std::string& text)
   {
      if (!text.empty())
      {
         texts.emplace_back(cell, text);
      }
   };

   if (const MapExtra* marked = session_->marked())
   {
      for (const auto& [cell, mark] : marked->marks(*session_))
      {
         if (visible.contains(cell))
         {
            add(cell, mark.text);
         }
      }

      return texts;
   }

   if (!session_->attributes_shown())
   {
      return texts;
   }

   map_cells::ChunkIndex chunks = map_cells::chunk_index(*session_->map());

   for (Cell cell : visible.cells())
   {
      auto chunk = chunks.find(chunk_of(cell));
      std::optional<int64_t> attributes =
         chunk != chunks.end() ? map_cells::attribute_in(chunk->second, cell) : std::nullopt;
      add(cell, attributes ? session_->attribute_text(*attributes) : "");
   }

   return texts;
}

void MapCanvas::draw_lines(const CellArea& visible)
{
   BRect rect = rect_of(visible);
   bool has_cell_lines = is_grid_shown_ && cell_size() >= kSmallestGridCell;

   auto choose_color = [&](int position)
   {
      bool is_chunk = (position & kChunkMask) == 0;
      SetHighColor(to_native(is_chunk ? view_colors::kChunkLine : view_colors::kGrid));
      return is_chunk || has_cell_lines;
   };

   // The far edge of the last cell gets a line too.
   for (int x = visible.x; x <= visible.x + visible.w; x++)
   {
      if (choose_color(x))
      {
         float at = (x - area_.x) * cell_size();
         StrokeLine(BPoint(at, rect.top), BPoint(at, rect.bottom));
      }
   }

   for (int y = visible.y; y <= visible.y + visible.h; y++)
   {
      if (choose_color(y))
      {
         float at = (y - area_.y) * cell_size();
         StrokeLine(BPoint(rect.left, at), BPoint(rect.right, at));
      }
   }
}

void MapCanvas::draw_frame(BRect rect)
{
   // Two one-pixel frames, one inside and one outside of the cells' edge.
   for (float ring = 0; ring < kFrameWidth; ring++)
   {
      StrokeRect(rect);
      rect.InsetBy(-1, -1);
   }
}

} // namespace jasper::app
