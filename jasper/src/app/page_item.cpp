/// @file
/// See page_item.h.
#include "page_item.h"

#include <algorithm>
#include <cmath>
#include <numeric>

#include <ControlLook.h>
#include <View.h>

#include "icons.h"
#include "panels/icon_names.h"

namespace jasper::app
{

namespace
{

/// Size of the icons: larger than on buttons, for these are the first ones looked for.
constexpr int32 kPageIcon = 24;

float middle_of(float first, float second)
{
   return std::floor(std::midpoint(first, second));
}

} // namespace

PageItem::PageItem(const char* title) : BStringItem(title), icon_(draw_icon(icon_of_page(title), kPageIcon))
{
}

void PageItem::Update(BView* owner, const BFont* font)
{
   BStringItem::Update(owner, font);

   if (icon_ != nullptr)
   {
      SetHeight(std::max(Height(), icon_->Bounds().Height() + be_control_look->DefaultLabelSpacing()));
   }
}

void PageItem::DrawItem(BView* owner, BRect frame, bool is_complete)
{
   owner->PushState();

   if (IsSelected() || is_complete)
   {
      owner->SetLowUIColor(IsSelected() ? B_LIST_SELECTED_BACKGROUND_COLOR : owner->ViewUIColor());
      owner->FillRect(frame, B_SOLID_LOW);
   }

   float gap = be_control_look->DefaultLabelSpacing();
   float left = frame.left + gap;

   if (icon_ != nullptr)
   {
      BRect picture = icon_->Bounds();
      owner->SetDrawingMode(B_OP_ALPHA);
      owner->DrawBitmap(icon_.get(), BPoint(left, middle_of(frame.top, frame.bottom - picture.Height())));
      owner->SetDrawingMode(B_OP_OVER);
      left += picture.Width() + 1 + gap;
   }

   // The words stand in the middle of the row's height.
   font_height letters;
   owner->GetFontHeight(&letters);
   float base = middle_of(frame.top + letters.ascent, frame.bottom - letters.descent);
   owner->SetHighUIColor(IsSelected() ? B_LIST_SELECTED_ITEM_TEXT_COLOR : B_LIST_ITEM_TEXT_COLOR);
   owner->DrawString(Text(), BPoint(left, base));
   owner->PopState();
}

} // namespace jasper::app
