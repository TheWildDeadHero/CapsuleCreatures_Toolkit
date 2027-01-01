/// @file
/// A page in the list of pages: its icon and its title.
#pragma once

#include <memory>

#include <Bitmap.h>
#include <StringItem.h>

namespace jasper::app
{

/// An entry of the page list.
class PageItem : public BStringItem
{
public:
   /// @param title  the page's title, which also decides its icon
   explicit PageItem(const char* title);

   void DrawItem(BView* owner, BRect frame, bool is_complete) override;
   void Update(BView* owner, const BFont* font) override;

private:
   std::unique_ptr<BBitmap> icon_;
};

} // namespace jasper::app
