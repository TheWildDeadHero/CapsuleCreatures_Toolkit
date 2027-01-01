/// @file
/// A window that shows a JSON file as a tree, to look at.
#pragma once

#include <Window.h>

#include "pages/json_file_panel.h"
#include "panels/node_view.h"
#include "window_host.h"

namespace jasper::app
{

/// It works on a copy of the file in its own thread, apart from the Studio.
class DataWindow : public BWindow
{
public:
   /// @param owner  the window it opens over
   DataWindow(const BWindow& owner, JsonFile file);
   ~DataWindow() override;

   void MessageReceived(BMessage* message) override;

private:
   void show_file();

   WindowHost host_;
   JsonFilePanel panel_;
   NodeView* view_;
};

} // namespace jasper::app
