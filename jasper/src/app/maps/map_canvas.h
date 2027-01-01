/// @file
/// Draws the edited map and turns the mouse into tool strokes.
#pragma once

#include <array>
#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include <View.h>

#include "editing/map_session.h"
#include "editing/map_stroke.h"

namespace jasper::app
{

/// The map, inside a scroll view. Only what has to be drawn again is, and moving the mouse repaints only the cells it
/// touches. The scroll bars always work, also during a stroke.
class MapCanvas : public BView
{
public:
   /// Zoom steps, in percent: 100 is one screen pixel per map pixel.
   static constexpr std::array<int, 7> kZoomLevels = {50, 100, 150, 200, 300, 400, 600};

   /// The zoom step a map opens at.
   static constexpr size_t kDefaultZoom = 3;

   MapCanvas();

   /// Called with the cell under the mouse, or nothing.
   std::function<void(std::optional<Cell>)> hovered;

   /// Called when the mouse wheel changed the zoom.
   std::function<void()> zoomed;

   /// Shows a session's map, or nothing (null).
   void show(MapSession* session);

   /// Draws again what the mouse would paint.
   void refresh_hover();

   size_t zoom() const;

   /// Changes the zoom step, keeping the middle of the view in place.
   void set_zoom(size_t step);

   /// Shows or hides the lines between the cells.
   void show_grid(bool shown);

   void Draw(BRect update) override;
   void FrameResized(float width, float height) override;
   void KeyDown(const char* bytes, int32 count) override;
   void MessageReceived(BMessage* message) override;
   void MouseDown(BPoint where) override;
   void MouseMoved(BPoint where, uint32 transit, const BMessage* dragged) override;
   void MouseUp(BPoint where) override;

private:
   /// Screen pixels per cell.
   float cell_size() const;

   BRect rect_of(const CellArea& cells) const;
   Cell cell_at(BPoint where) const;

   /// The cells of the map shown inside a rectangle.
   CellArea cells_in(BRect rect) const;

   /// The cells a click would touch: Paint puts the whole stamp down.
   CellArea hover_area(Cell cell) const;

   void scroll_to(BPoint corner);
   void update_scroll_bars();
   void set_hover(std::optional<Cell> cell);
   void drop_stroke();

   void draw_texts(const CellArea& visible);

   /// The text drawn over each cell that has one: the marks', else the attribute's.
   std::vector<std::pair<Cell, std::string>> texts_of(const CellArea& visible) const;
   void draw_lines(const CellArea& visible);
   void draw_frame(BRect rect);

   MapSession* session_ = nullptr;
   CellArea area_;
   std::optional<std::string> shown_map_;
   size_t zoom_ = kDefaultZoom;
   bool is_grid_shown_ = true;
   std::optional<Cell> hover_;
   std::optional<MapStroke> stroke_;

   /// Whether the drag in progress picks (right button) rather than paints.
   bool is_picking_ = false;
};

} // namespace jasper::app
