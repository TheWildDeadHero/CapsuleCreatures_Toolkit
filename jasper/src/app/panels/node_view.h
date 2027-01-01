/// @file
/// The view a page or a form is shown in.
#pragma once

#include <GroupView.h>

#include "panels/layout_widgets.h"

namespace jasper::app
{

class NodeView : public BGroupView
{
public:
   /// @param dispatch  hands work to the thread that owns the page
   explicit NodeView(Dispatch dispatch);

   /// Shows a view of a page. Controls of the one before stay where they still fit.
   /// @param node  the view, without embedded panels (see expanded())
   void show(const Node& node);

   /// Hands over what was typed but not entered yet.
   void commit();

private:
   Dispatch dispatch_;
   WidgetSlot slot_;
};

} // namespace jasper::app
