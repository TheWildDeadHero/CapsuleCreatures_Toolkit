/// @file
/// Tabs whose pages are laid out anew when they are shown, and whose row of titles scrolls.
#pragma once

#include <algorithm>

#include <TabView.h>

namespace jasper::app
{

/// Tabs. Haiku does not lay out a hidden page, so a control that changed its size there would keep the old one. Nor
/// does it reach titles that are wider than the window: here the row moves to the chosen one, and with the wheel.
class PageTabs : public BTabView
{
public:
   using BTabView::BTabView;

   void Select(int32 index) override
   {
      BTabView::Select(index);
      show_title(index);

      if (BView* page = ViewForTab(index))
      {
         constexpr bool kWithDescendants = true;
         page->InvalidateLayout(kWithDescendants);
      }
   }

   BRect TabFrame(int32 index) const override
   {
      return BTabView::TabFrame(index).OffsetByCopy(-scrolled_, 0);
   }

   void FrameResized(float width, float height) override
   {
      BTabView::FrameResized(width, height);
      show_title(Selection());
   }

   void MessageReceived(BMessage* message) override
   {
      float turned = 0;
      BPoint pointer;
      uint32 buttons = 0;

      if (message->what == B_MOUSE_WHEEL_CHANGED && message->FindFloat("be:wheel_delta_y", &turned) == B_OK)
      {
         GetMouse(&pointer, &buttons, false);

         if (pointer.y <= TabHeight())
         {
            constexpr float kStep = 60;
            scroll_to(scrolled_ + turned * kStep);
            return;
         }
      }

      BTabView::MessageReceived(message);
   }

private:
   /// Moves the row so that a title and the ends of its neighbours can be seen and clicked.
   void show_title(int32 index)
   {
      if (index < 0 || index >= CountTabs())
      {
         return;
      }

      constexpr float kNeighbour = 40;
      BRect title = BTabView::TabFrame(index);
      float farthest_right = std::max(title.left - kNeighbour, 0.0F);
      float farthest_left = title.right + kNeighbour - Bounds().Width();
      scroll_to(std::min(std::max(scrolled_, farthest_left), farthest_right));
   }

   void scroll_to(float place)
   {
      float all = CountTabs() > 0 ? BTabView::TabFrame(CountTabs() - 1).right : 0;
      float wanted = std::clamp(place, 0.0F, std::max(all - Bounds().Width(), 0.0F));

      if (wanted != scrolled_)
      {
         scrolled_ = wanted;
         Invalidate();
      }
   }

   float scrolled_ = 0;   ///< How far the row of titles is moved to the left.
};

} // namespace jasper::app
