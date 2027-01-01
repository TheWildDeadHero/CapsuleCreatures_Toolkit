/// @file
/// See gallery_widget.h.
#include "panels/gallery_widget.h"

#include <algorithm>
#include <cmath>

#include <ScrollBar.h>
#include <String.h>
#include <Window.h>

#include "maps/image_bitmap.h"
#include "panels/picture_widget.h"

namespace jasper::app
{

namespace
{

/// Side of a picture, room around it, and an item's width in characters, in pixels where nothing else is said.
constexpr float kPicture = 32;
constexpr float kRoom = 4;
constexpr float kItemWidth = 11;

/// Lines and items a gallery shows at least.
constexpr float kSmallestLines = 5;
constexpr float kSmallestItems = 2;

float item_width()
{
   return character_width(kItemWidth);
}

float item_height()
{
   return kRoom + kPicture + line_height(1) + kRoom;
}

} // namespace

// -- the pictures -----------------------------------------------------------------------------------------------------

GalleryView::GalleryView(GalleryWidget& gallery) :
   BView("pictures", B_WILL_DRAW | B_FRAME_EVENTS | B_NAVIGABLE), gallery_(gallery)
{
   SetViewUIColor(B_LIST_BACKGROUND_COLOR);
   SetExplicitMinSize(BSize(item_width() * kSmallestItems, line_height(kSmallestLines)));
}

int GalleryView::columns() const
{
   return std::max(1, static_cast<int>((Bounds().Width() + 1) / item_width()));
}

BRect GalleryView::frame_of(int item) const
{
   float left = std::floor(static_cast<float>(item % columns()) * item_width());
   float top = std::floor(static_cast<float>(item / columns()) * item_height());
   return BRect(left, top, left + std::floor(item_width()) - 1, top + std::floor(item_height()) - 1);
}

void GalleryView::Draw(BRect update)
{
   const GalleryNode& gallery = gallery_.gallery();
   font_height height;
   GetFontHeight(&height);

   for (int item = 0; item < static_cast<int>(gallery.items.size()); item++)
   {
      BRect frame = frame_of(item);

      if (!frame.Intersects(update))
      {
         continue;
      }

      bool is_selected = item == gallery_.selected();
      rgb_color back = ui_color(is_selected ? B_LIST_SELECTED_BACKGROUND_COLOR : B_LIST_BACKGROUND_COLOR);
      SetDrawingMode(B_OP_COPY);
      SetHighColor(back);
      FillRect(frame);
      SetLowColor(back);

      float left = middle(frame.left, frame.right - kPicture);
      BRect picture(left, frame.top + kRoom, left + kPicture - 1, frame.top + kRoom + kPicture - 1);

      if (const BBitmap* bitmap = gallery_.bitmap(item))
      {
         SetHighColor(make_color(0, 0, 0));
         FillRect(picture);
         SetDrawingMode(B_OP_ALPHA);
         SetBlendingMode(B_PIXEL_ALPHA, B_ALPHA_OVERLAY);
         DrawBitmap(bitmap, bitmap->Bounds(), picture);
      }

      BString name(gallery.items[static_cast<size_t>(item)].id.c_str());
      TruncateString(&name, B_TRUNCATE_MIDDLE, frame.Width() - kRoom);
      SetDrawingMode(B_OP_OVER);
      SetHighColor(ui_color(is_selected ? B_LIST_SELECTED_ITEM_TEXT_COLOR : B_LIST_ITEM_TEXT_COLOR));
      DrawString(name.String(), BPoint(middle(frame.left, frame.right - StringWidth(name.String())),
                                       std::round(picture.bottom + height.ascent + 1)));
   }
}

void GalleryView::MouseDown(BPoint where)
{
   MakeFocus();

   for (int item = 0; item < static_cast<int>(gallery_.gallery().items.size()); item++)
   {
      if (frame_of(item).Contains(where))
      {
         gallery_.choose(item);
         return;
      }
   }
}

void GalleryView::KeyDown(const char* bytes, int32 count)
{
   int step = 0;

   switch (*bytes)
   {
   case B_LEFT_ARROW:
      step = -1;
      break;

   case B_RIGHT_ARROW:
      step = 1;
      break;

   case B_UP_ARROW:
      step = -columns();
      break;

   case B_DOWN_ARROW:
      step = columns();
      break;

   default:
      BView::KeyDown(bytes, count);
      return;
   }

   int next = gallery_.selected() + step;

   if (next >= 0 && next < static_cast<int>(gallery_.gallery().items.size()))
   {
      gallery_.choose(next);
   }
}

void GalleryView::FrameResized(float, float)
{
   update_bar();
   Invalidate();
}

void GalleryView::MessageReceived(BMessage* message)
{
   if (std::optional<std::string> text = dropped_text(*message))
   {
      gallery_.drop(*text);
      return;
   }

   BView::MessageReceived(message);
}

void GalleryView::update_bar()
{
   if (BScrollBar* bar = ScrollBar(B_VERTICAL))
   {
      auto count = static_cast<int>(gallery_.gallery().items.size());
      float whole = count > 0 ? frame_of(count - 1).bottom + 1 : 0;
      float shown = Bounds().Height() + 1;
      bar->SetRange(0, std::max(0.0f, whole - shown));
      bar->SetProportion(std::min(1.0f, shown / std::max(whole, 1.0f)));
      bar->SetSteps(item_height(), std::max(item_height(), shown - item_height()));
   }
}

void GalleryView::reveal(int item)
{
   BRect frame = frame_of(item);
   BRect shown = Bounds();

   if (frame.top < shown.top)
   {
      ScrollTo(BPoint(0, frame.top));
   }
   else if (frame.bottom > shown.bottom)
   {
      ScrollTo(BPoint(0, frame.bottom - shown.Height()));
   }
}

// -- the widget -------------------------------------------------------------------------------------------------------

GalleryWidget::GalleryWidget(const Dispatch& dispatch) :
   BScrollView("gallery", nullptr, 0, false, true), Widget(dispatch), pictures_(new GalleryView(*this))
{
   SetTarget(pictures_);
}

BView* GalleryWidget::view()
{
   return this;
}

const GalleryNode& GalleryWidget::gallery() const
{
   return shown_;
}

const BBitmap* GalleryWidget::bitmap(int item) const
{
   return bitmaps_[static_cast<size_t>(item)].get();
}

int GalleryWidget::selected() const
{
   auto found = std::ranges::find(shown_.items, shown_.selected, &GalleryNode::Item::id);
   return found != shown_.items.end() ? static_cast<int>(found - shown_.items.begin()) : -1;
}

void GalleryWidget::choose(int item)
{
   dispatch([select = shown_.select, id = shown_.items[static_cast<size_t>(item)].id] { select(id); });
}

void GalleryWidget::drop(const std::string& text)
{
   if (shown_.drop)
   {
      dispatch([drop = shown_.drop, text] { drop(text); });
   }
}

void GalleryWidget::show_node(const Node& node)
{
   const GalleryNode& next = std::get<GalleryNode>(node.kind);
   bool is_same = std::ranges::equal(shown_.items, next.items, [](const auto& a, const auto& b)
   {
      return a.id == b.id && a.image == b.image;
   });
   bool is_other_choice = next.selected != shown_.selected;
   shown_ = next;

   if (!is_same)
   {
      bitmaps_.clear();

      for (const GalleryNode::Item& item : shown_.items)
      {
         bitmaps_.push_back(item.image != nullptr ? to_bitmap(*item.image) : nullptr);
      }

      pictures_->update_bar();
   }

   if (is_other_choice && selected() >= 0)
   {
      pictures_->reveal(selected());
   }

   if (!is_same || is_other_choice)
   {
      pictures_->Invalidate();
   }
}

void GalleryWidget::enable(bool)
{
   // The pictures stay readable; the page ignores what is chosen in a disabled gallery.
}

} // namespace jasper::app
