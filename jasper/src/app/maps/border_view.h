/// @file
/// The map's border pattern, to look at and to paint.
#pragma once

#include <optional>
#include <vector>

#include <View.h>

#include "editing/map_session.h"

namespace jasper::app
{

/// The border pattern: every shown layer is drawn, the current one is painted. The tools work as on the map; the right
/// button picks.
class BorderView : public BView
{
public:
   BorderView();

   /// Shows a session's border, or nothing (null).
   void show(MapSession* session);

   void Draw(BRect update) override;
   void MouseDown(BPoint where) override;
   void MouseMoved(BPoint where, uint32 transit, const BMessage* dragged) override;
   void MouseUp(BPoint where) override;

private:
   std::optional<Cell> cell_at(BPoint where) const;

   MapSession* session_ = nullptr;
   CellArea area_;
   std::vector<Cell> drag_;
};

} // namespace jasper::app
