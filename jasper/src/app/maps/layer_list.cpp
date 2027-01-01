/// @file
/// See layer_list.h.
#include "maps/layer_list.h"

#include <algorithm>
#include <cmath>

#include <ControlLook.h>
#include <Font.h>

#include "worlds/map_layers.h"

namespace jasper::app
{

namespace
{

/// Pixels beside the check box, and above and below a row's content.
constexpr float kPadding = 4;
constexpr float kInset = 2;

/// Layers the list has room for at least: the attributes and every background.
constexpr int kShownRows = kMaxLayers + 1;

float row_height(const BFont& font)
{
   font_height height;
   font.GetHeight(&height);
   return std::ceil(height.ascent + height.descent) + kInset + kInset;
}

} // namespace

/// One layer: its check box and its name.
class LayerList::LayerItem : public BListItem
{
public:
   LayerItem(std::optional<int> tile_layer, std::string name, bool shown) :
      layer(tile_layer), label(std::move(name)), is_shown(shown)
   {
   }

   /// Where the check box is in the item.
   static BRect box_in(BRect frame)
   {
      float side = frame.Height() - kInset - kInset;
      BPoint corner(frame.left + kPadding, frame.top + kInset);
      return BRect(corner, corner + BPoint(side, side));
   }

   void Update(BView* owner, const BFont* font) override
   {
      BListItem::Update(owner, font);
      SetHeight(row_height(*font));
   }

   void DrawItem(BView* owner, BRect frame, bool) override
   {
      rgb_color background = ui_color(IsSelected() ? B_LIST_SELECTED_BACKGROUND_COLOR : B_LIST_BACKGROUND_COLOR);
      owner->SetLowColor(background);
      owner->FillRect(frame, B_SOLID_LOW);

      BRect box = box_in(frame);
      float text_left = box.right + kPadding;
      be_control_look->DrawCheckBox(owner, box, frame, ui_color(B_CONTROL_BACKGROUND_COLOR),
                                    is_shown ? BControlLook::B_ACTIVATED : 0);

      font_height height;
      owner->GetFontHeight(&height);
      owner->SetHighColor(ui_color(IsSelected() ? B_LIST_SELECTED_ITEM_TEXT_COLOR : B_LIST_ITEM_TEXT_COLOR));
      owner->DrawString(label.c_str(), BPoint(text_left, frame.top + kInset + std::ceil(height.ascent)));
   }

   std::optional<int> layer;   ///< The tile layer, or nothing for the attributes.
   std::string label;
   bool is_shown;
};

LayerList::LayerList() : BListView("layers")
{
   float width = be_plain_font->StringWidth("Attributes (collision, behavior, ...)") + kPadding * kShownRows;
   SetExplicitMinSize(BSize(width, row_height(*be_plain_font) * kShownRows + kPadding));
}

LayerList::~LayerList() = default;

void LayerList::show(const MapSession* session)
{
   std::vector<std::unique_ptr<LayerItem>> wanted;

   if (session != nullptr && session->map() != nullptr)
   {
      std::vector<const json::Object*> layers = session->layers();
      std::vector<int> order = map_layers::draw_order(*session->map());
      wanted.push_back(std::make_unique<LayerItem>(std::nullopt, "Attributes (collision, behavior, ...)",
                                                   session->attributes_shown()));

      for (auto layer = order.rbegin(); layer != order.rend(); ++layer)
      {
         wanted.push_back(std::make_unique<LayerItem>(
            *layer, map_layers::label(*layers[static_cast<size_t>(*layer)]), session->is_shown(*layer)));
      }
   }

   // Rows that stay are changed in place, so the list does not flicker on every edit.
   while (items_.size() > wanted.size())
   {
      RemoveItem(static_cast<int32>(items_.size()) - 1);
      items_.pop_back();
   }

   for (size_t i = 0; i < wanted.size(); i++)
   {
      if (i == items_.size())
      {
         items_.push_back(std::move(wanted[i]));
         AddItem(items_.back().get());
      }
      else if (items_[i]->layer != wanted[i]->layer || items_[i]->label != wanted[i]->label ||
               items_[i]->is_shown != wanted[i]->is_shown)
      {
         items_[i]->layer = wanted[i]->layer;
         items_[i]->label = wanted[i]->label;
         items_[i]->is_shown = wanted[i]->is_shown;
         InvalidateItem(static_cast<int32>(i));
      }

      if (items_[i]->layer == session->layer() && !IsItemSelected(static_cast<int32>(i)))
      {
         Select(static_cast<int32>(i));
      }
   }
}

std::optional<int> LayerList::layer_of(int32 index) const
{
   return items_.at(static_cast<size_t>(index))->layer;
}

void LayerList::MouseDown(BPoint where)
{
   int32 index = IndexOf(where);

   if (index >= 0 && where.x <= LayerItem::box_in(ItemFrame(index)).right)
   {
      const LayerItem& clicked = *items_[static_cast<size_t>(index)];

      if (visibility_changed)
      {
         visibility_changed(clicked.layer, !clicked.is_shown);
      }

      return;
   }

   BListView::MouseDown(where);
}

} // namespace jasper::app
