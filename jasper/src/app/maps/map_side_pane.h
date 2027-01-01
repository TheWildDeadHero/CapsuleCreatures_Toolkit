/// @file
/// The pane beside the map: its layers, the current layer's settings or the attribute being painted, the border, the
/// tilesets and the palette.
#pragma once

#include <optional>
#include <string>

#include <CardView.h>
#include <CheckBox.h>
#include <SplitView.h>
#include <StringView.h>
#include <TextControl.h>

#include "choice_field.h"
#include "editing/map_session.h"
#include "maps/border_view.h"
#include "maps/layer_list.h"
#include "maps/palette_view.h"

namespace jasper::app
{

/// The pane. The controls' messages arrive after the fact, so each handler compares with the session first: a control
/// that was only filled changes nothing.
class MapSidePane : public BSplitView
{
public:
   MapSidePane();

   /// Shows a session, or nothing (null).
   void show(MapSession* session);

   /// Shows what is painted next.
   void show_pick();

   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

private:
   BView* make_layer_page();
   BView* make_border_page();

   void fill_settings();
   void fill_field();

   /// Names the metatile under the mouse, or what is picked.
   void show_name(const std::optional<std::string>& hovered);

   void edit_layer();
   void add_layer();
   void remove_layer();
   void choose_tilesets();
   void choose_backdrop();
   void set_typed_value();

   MapSession* session_ = nullptr;

   LayerList* layers_;
   BCardView* settings_;       ///< The current layer's settings, or the attribute's.
   ChoiceField* layer_bg_;
   ChoiceField* layer_priority_;
   ChoiceField* layer_purpose_;

   ChoiceField* field_;
   BCardView* field_values_;   ///< One of the four controls below, as the attribute needs it.
   ChoiceField* field_choice_;
   BTextControl* field_number_;
   ChoiceField* field_behavior_;
   ChoiceField* field_encounter_;

   BorderView* border_;
   ChoiceField* border_w_;
   ChoiceField* border_h_;
   BCheckBox* every_metatile_;
   BStringView* tilesets_;
   PaletteView* palette_;
   BStringView* palette_name_;
};

} // namespace jasper::app
