/// @file
/// The widget of a picture: enlarged, with lines and frames over it, and a mouse that works in its pixels.
#pragma once

#include <memory>
#include <optional>
#include <string>

#include <Bitmap.h>
#include <View.h>

#include "drawing/map_scene.h"
#include "panels/widget.h"

namespace jasper::app
{

/// @name Dragging between controls
///@{

/// Starts dragging something out of a view.
/// @param zoom  how much its picture is enlarged
void start_drag(BView& source, const Carried& carried, int zoom);

/// The text a message brings when it was dragged from a control of this program, or nothing.
std::optional<std::string> dropped_text(const BMessage& message);
///@}

class PictureWidget : public BView, public Widget
{
public:
   explicit PictureWidget(const Dispatch& dispatch);

   BView* view() override;
   BSize MinSize() override;
   BSize MaxSize() override;
   BSize PreferredSize() override;
   void Draw(BRect update) override;
   void MouseDown(BPoint where) override;
   void MouseMoved(BPoint where, uint32 transit, const BMessage* dragged) override;
   void MouseUp(BPoint where) override;
   void KeyDown(const char* bytes, int32 count) override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   /// The size of the enlarged picture.
   BSize size() const;

   /// The picture's pixel at a place of the view.
   Cell pixel_at(BPoint where) const;

   /// The place of an area of pixels in the view.
   BRect frame_of(const CellArea& area) const;

   void send(PictureEvent::Kind kind, Cell at, bool is_secondary = false, const std::string& key = {});
   void draw_checkers(BRect update);
   void draw_lines(int step, const Tint& tint);

   PictureNode shown_;
   std::unique_ptr<BBitmap> bitmap_;
   bool is_enabled_ = true;
   bool is_pressed_ = false;

   /// The pixel the mouse was at last.
   std::optional<Cell> last_;
};

} // namespace jasper::app
