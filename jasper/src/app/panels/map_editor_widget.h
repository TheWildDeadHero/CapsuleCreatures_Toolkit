/// @file
/// The widget of the map editor: the maps on the left, the map and its tools in the middle, the layers and the palette
/// on the right.
#pragma once

#include <vector>

#include <Button.h>
#include <CheckBox.h>
#include <GroupView.h>
#include <StringView.h>

#include "choice_field.h"
#include "editing/map_session.h"
#include "maps/map_canvas.h"
#include "maps/map_side_pane.h"
#include "maps/map_tree.h"
#include "panels/node_view.h"
#include "panels/widget.h"

namespace jasper::app
{

class MapEditorWidget : public BGroupView, public Widget
{
public:
   explicit MapEditorWidget(const Dispatch& dispatch);

   BView* view() override;
   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   /// Shows everything again after a change.
   void show_all();

   /// Makes a button for each of the session's extra tools, once.
   void make_extra_buttons();

   /// Shows which tool is in use, with an extra tool's settings.
   void show_tools();

   /// The page's, which removes the widget before it lets go of the session.
   MapSession* session_ = nullptr;
   MapTree* maps_;
   MapCanvas* canvas_;
   MapSidePane* side_;
   BGroupView* tool_row_;
   BGroupView* extra_row_;   ///< The tools for events, objects and the like.
   std::vector<BButton*> tools_;

   /// One button for each of the session's extra tools, in their order.
   std::vector<BButton*> extras_;
   ChoiceField* marks_;
   NodeView* settings_;
   BCheckBox* grid_;
   BCheckBox* fade_;
   ChoiceField* zoom_;
   BStringView* cell_info_;
   BStringView* summary_;
   BStringView* problem_;
   NodeView* found_;   ///< What else is worth telling about the map.
};

} // namespace jasper::app
