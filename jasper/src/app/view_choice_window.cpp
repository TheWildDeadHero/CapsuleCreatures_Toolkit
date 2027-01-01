/// @file
/// See view_choice_window.h.
#include "view_choice_window.h"

#include <array>

#include <Application.h>
#include <Button.h>
#include <ControlLook.h>
#include <GroupView.h>
#include <LayoutBuilder.h>
#include <StringView.h>

#include "panels/control_widgets.h"

namespace jasper::app
{

namespace
{

constexpr uint32 kContinue = 'jCnt';
constexpr uint32 kPicked = 'jPck';

/// A rectangle of the small pictures, in parts of their size.
struct Box
{
   float left;
   float top;
   float right;
   float bottom;
};

/// The windows of each view.
constexpr std::array<Box, 3> kHaikuWindows = {{{0.04f, 0.1f, 0.4f, 0.5f}, {0.3f, 0.26f, 0.8f, 0.8f},
                                               {0.52f, 0.46f, 0.96f, 0.94f}}};
constexpr std::array<Box, 1> kPythonWindows = {{{0.08f, 0.1f, 0.92f, 0.92f}}};

/// Width and height of a picture, in widths of the letter m.
constexpr float kPictureWidth = 22;
constexpr float kPictureHeight = 13;

/// Height of a window's tab, its width and that of the list of pages in the picture, in parts of the window.
constexpr float kTabHeight = 0.07f;
constexpr float kTabWidth = 0.5f;
constexpr float kPageList = 0.22f;

/// Pixels of a window's edge in the picture.
constexpr float kEdge = 2;

/// A small drawing of how the windows of a view stand on the screen. A click chooses the view.
class ViewPicture : public BView
{
public:
   explicit ViewPicture(StudioView view) : BView("picture", B_WILL_DRAW), view_(view)
   {
      float unit = be_plain_font->StringWidth("m");
      SetExplicitSize(BSize(kPictureWidth * unit, kPictureHeight * unit));
      SetViewUIColor(B_DESKTOP_COLOR);
   }

   void Draw(BRect) override
   {
      if (view_ == StudioView::Haiku)
      {
         for (const Box& box : kHaikuWindows)
         {
            draw_window(box);
         }

         return;
      }

      for (const Box& box : kPythonWindows)
      {
         BRect inside = draw_window(box);
         inside.right = inside.left + inside.Width() * kPageList;
         SetHighUIColor(B_LIST_BACKGROUND_COLOR);
         FillRect(inside);
      }
   }

   void MouseDown(BPoint) override
   {
      BMessage picked(kPicked);
      picked.AddInt32(kViewField, static_cast<int32>(view_));
      Window()->PostMessage(&picked);
   }

private:
   /// @return the part inside its frame
   BRect draw_window(const Box& box)
   {
      BSize size = Bounds().Size();
      BRect frame(box.left * size.width, box.top * size.height, box.right * size.width, box.bottom * size.height);
      BRect tab = frame;
      tab.bottom = frame.top + 1;
      tab.top = frame.top - size.height * kTabHeight;
      tab.right = frame.left + frame.Width() * kTabWidth;
      SetHighUIColor(B_WINDOW_TAB_COLOR);
      FillRect(tab);
      SetHighUIColor(B_PANEL_BACKGROUND_COLOR);
      FillRect(frame);
      SetHighUIColor(B_PANEL_BACKGROUND_COLOR, B_DARKEN_3_TINT);
      StrokeRect(tab);
      StrokeRect(frame);
      return frame.InsetByCopy(kEdge, kEdge);
   }

   StudioView view_;
};

/// A view's picture above its button and what it means.
BGroupView* make_choice(StudioView view, BRadioButton* button, const char* meaning)
{
   auto* words = new BStringView("meaning", meaning);
   auto* choice = new BGroupView(B_VERTICAL, B_USE_SMALL_SPACING);
   BLayoutBuilder::Group<>(choice)
      .Add(new ViewPicture(view))
      .Add(button)
      .Add(words);
   return choice;
}

} // namespace

ViewChoiceWindow::ViewChoiceWindow() :
   BWindow(BRect(), "Welcome to CapsuleCreatures Studio", B_TITLED_WINDOW,
           B_NOT_ZOOMABLE | B_NOT_RESIZABLE | B_ASYNCHRONOUS_CONTROLS | B_AUTO_UPDATE_SIZE_LIMITS | B_CLOSE_ON_ESCAPE),
   haiku_(new BRadioButton("haiku", "A window for each page", nullptr)),
   python_(new BRadioButton("python", "Python editor's layout", nullptr))
{
   auto* heading = new BStringView("heading", "How should the Studio be arranged?");
   apply_style(*heading, TextStyle::Heading);
   auto* go_on = new BButton("continue", "Continue", new BMessage(kContinue));
   haiku_->SetValue(B_CONTROL_ON);

   BLayoutBuilder::Group<>(this, B_VERTICAL)
      .SetInsets(B_USE_WINDOW_SPACING)
      .Add(heading)
      .AddGroup(B_HORIZONTAL, B_USE_BIG_SPACING)
         .Add(make_choice(StudioView::Haiku, haiku_, "As other Haiku applications do it"))
         .Add(make_choice(StudioView::Python, python_, "Everything in one window"))
      .End()
      .Add(new BStringView("later", "You can change this at any time in the View menu."))
      .AddGroup(B_HORIZONTAL)
         .AddGlue()
         .Add(go_on)
      .End();

   SetDefaultButton(go_on);
   CenterOnScreen();
}

void ViewChoiceWindow::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kPicked:
   {
      bool is_haiku = message->GetInt32(kViewField, 0) == static_cast<int32>(StudioView::Haiku);
      haiku_->SetValue(is_haiku ? B_CONTROL_ON : B_CONTROL_OFF);
      python_->SetValue(is_haiku ? B_CONTROL_OFF : B_CONTROL_ON);
      break;
   }

   case kContinue:
   {
      StudioView view = haiku_->Value() == B_CONTROL_ON ? StudioView::Haiku : StudioView::Python;
      BMessage chosen(kViewChosen);
      chosen.AddInt32(kViewField, static_cast<int32>(view));
      be_app->PostMessage(&chosen);
      is_chosen_ = true;
      PostMessage(B_QUIT_REQUESTED);
      break;
   }

   default:
      BWindow::MessageReceived(message);
      break;
   }
}

bool ViewChoiceWindow::QuitRequested()
{
   if (!is_chosen_)
   {
      be_app->PostMessage(B_QUIT_REQUESTED);
   }

   return true;
}

} // namespace jasper::app
