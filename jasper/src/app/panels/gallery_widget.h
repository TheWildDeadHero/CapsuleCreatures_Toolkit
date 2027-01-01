/// @file
/// The widget of a gallery: small pictures with their names, as many side by side as fit.
#pragma once

#include <memory>
#include <string>
#include <vector>

#include <Bitmap.h>
#include <ScrollView.h>
#include <View.h>

#include "panels/widget.h"

namespace jasper::app
{

class GalleryWidget;

/// The pictures.
class GalleryView : public BView
{
public:
   explicit GalleryView(GalleryWidget& gallery);

   void Draw(BRect update) override;
   void MouseDown(BPoint where) override;
   void KeyDown(const char* bytes, int32 count) override;
   void FrameResized(float width, float height) override;
   void MessageReceived(BMessage* message) override;

   /// Fits the scroll bar to the pictures.
   void update_bar();

   /// Scrolls to an item.
   void reveal(int item);

private:
   int columns() const;
   BRect frame_of(int item) const;

   GalleryWidget& gallery_;
};

class GalleryWidget : public BScrollView, public Widget
{
public:
   explicit GalleryWidget(const Dispatch& dispatch);

   BView* view() override;

   /// @name For the pictures
   ///@{
   const GalleryNode& gallery() const;
   const BBitmap* bitmap(int item) const;

   /// The chosen item, or -1.
   int selected() const;
   void choose(int item);
   void drop(const std::string& text);
   ///@}

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   GalleryNode shown_;
   std::vector<std::unique_ptr<BBitmap>> bitmaps_;
   GalleryView* pictures_;
};

} // namespace jasper::app
