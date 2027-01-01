/// @file
/// See node_view.h.
#include "panels/node_view.h"

namespace jasper::app
{

NodeView::NodeView(Dispatch dispatch) : BGroupView(B_VERTICAL, 0), dispatch_(std::move(dispatch))
{
}

void NodeView::show(const Node& node)
{
   slot_.show(node, dispatch_, [this](BView* added) { AddChild(added); });
}

void NodeView::commit()
{
   if (Widget* widget = slot_.widget())
   {
      widget->commit();
   }
}

} // namespace jasper::app
