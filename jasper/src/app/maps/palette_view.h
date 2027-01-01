/// @file
/// The metatiles of the map's tilesets.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>

#include <Bitmap.h>
#include <View.h>

#include "editing/map_session.h"
#include "editing/palette.h"

namespace jasper::app
{

/// The palette, inside a scroll view. A click picks a metatile; a drag picks a rectangle inside one tileset.
class PaletteView : public BView
{
public:
   PaletteView();

   /// Called with the metatile under the mouse, or nothing.
   std::function<void(std::optional<std::string>)> hovered;

   /// Shows a session's palette, or nothing (null).
   void show(MapSession* session);

   void Draw(BRect update) override;
   void FrameResized(float width, float height) override;
   void MouseDown(BPoint where) override;
   void MouseMoved(BPoint where, uint32 transit, const BMessage* dragged) override;
   void MouseUp(BPoint where) override;

private:
   void arrange();

   MapSession* session_ = nullptr;
   PaletteLayout layout_;
   std::optional<PalettePosition> anchor_;

   /// The session's atlas, and the version it was made from.
   std::unique_ptr<BBitmap> atlas_;
   int atlas_version_ = 0;
};

} // namespace jasper::app
