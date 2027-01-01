/// @file
/// The map's layers, each with a check box that shows or hides it.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include <ListView.h>

#include "editing/map_session.h"

namespace jasper::app
{

/// The list of layers, front to back, below the attributes.
class LayerList : public BListView
{
public:
   LayerList();
   ~LayerList() override;

   /// Called when the user clicks a check box: the tile layer (nothing: the attributes) and whether to show it.
   std::function<void(std::optional<int> layer, bool shown)> visibility_changed;

   /// Shows a session's layers, or nothing (null).
   void show(const MapSession* session);

   /// The layer of an entry; the first one is the attributes'.
   std::optional<int> layer_of(int32 index) const;

   void MouseDown(BPoint where) override;

private:
   class LayerItem;

   std::vector<std::unique_ptr<LayerItem>> items_;
};

} // namespace jasper::app
