/// @file
/// See page_window.h.
#include "page_window.h"

#include <algorithm>

#include <Autolock.h>
#include <LayoutBuilder.h>
#include <Screen.h>
#include <TextView.h>

#include "dialogs.h"
#include "settings/view_setting.h"
#include "studio_commands.h"
#include "tasks.h"
#include "text.h"

namespace jasper::app
{

namespace
{

/// Size a page opens at the first time, in widths of the letter m, and how far it stands from the one before.
constexpr float kStartWidth = 100;
constexpr float kStartHeight = 62;
constexpr float kStep = 3;

constexpr uint32 kComeToFront = 'jFrt';

/// Menus before the page's own: File and Edit. The list of windows comes after them.
constexpr int32 kOwnMenus = 2;

} // namespace

BPoint first_corner(const BRect& screen, int32 place)
{
   float step = static_cast<float>(place + 1) * kStep * be_plain_font->StringWidth("m");
   return screen.LeftTop() + BPoint(step, step);
}

PageWindow::PageWindow(Studio& studio, StudioPage& page, BLocker& lock, const Dispatch& dispatch,
                       const BMessenger& main) :
   BWindow(BRect(), page.title().c_str(), B_TITLED_WINDOW, B_ASYNCHRONOUS_CONTROLS | B_AUTO_UPDATE_SIZE_LIMITS),
   studio_(studio), page_(page), lock_(lock), dispatch_(dispatch), main_(main), menus_(new BMenuBar("menus")),
   place_(new BGroupView(B_VERTICAL, 0)), view_(new NodeView(dispatch)), status_(new StatusLine()), page_menus_(*menus_, kOwnMenus),
   openings_(studio.openings())
{
   add_menus();
   place_->AddChild(view_);

   BLayoutBuilder::Group<>(this, B_VERTICAL, 0)
      .Add(menus_)
      .AddGroup(B_VERTICAL)
         .SetInsets(B_USE_SMALL_SPACING)
         .Add(place_)
      .End()
      .AddGroup(B_HORIZONTAL)
         .SetInsets(B_USE_SMALL_SPACING, 0)
         .Add(status_)
      .End();

   refresh();
   take_place();

   // The thread starts with the window hidden; come_to_front() shows it.
   Hide();
   Show();
}

PageWindow::~PageWindow()
{
   // The controls look at the page until they are gone.
   BAutolock guard(lock_);
   view_->RemoveSelf();
   delete view_;
}

void PageWindow::add_menus()
{
   auto* pages = new BMenu("Window");
   pages->AddItem(new BMenuItem("Main window", new BMessage(kShowProject), '0'));
   pages->AddSeparatorItem();

   for (size_t i = 0; i < studio_.pages().size(); i++)
   {
      auto* shown = new BMessage(kShowPage);
      shown->AddInt32(kEntry, static_cast<int32>(i));
      pages->AddItem(new BMenuItem(studio_.pages()[i]->title().c_str(), shown, static_cast<char>('1' + i)));
   }

   save_item_ = new BMenuItem("Save", new BMessage(kSavePage), 'S');
   save_all_item_ = new BMenuItem("Save all", new BMessage(kSave), 'S', B_SHIFT_KEY);
   undo_item_ = new BMenuItem("Undo", new BMessage(B_UNDO), 'Z');
   redo_item_ = new BMenuItem("Redo", new BMessage(B_REDO), 'Z', B_SHIFT_KEY);

   BLayoutBuilder::Menu<>(menus_)
      .AddMenu("File")
         .AddItem(save_item_)
         .AddItem(save_all_item_)
         .AddSeparator()
         .AddItem("Close", B_QUIT_REQUESTED, 'W')
      .End()
      .AddMenu("Edit")
         .AddItem(undo_item_)
         .AddItem(redo_item_)
      .End()
      .AddItem(pages);
}

void PageWindow::DispatchMessage(BMessage* message, BHandler* target)
{
   BAutolock guard(lock_);

   if (openings_ != studio_.openings())
   {
      start_again();

      // The message may be for a control that is gone.
      if (IndexOf(target) < 0)
      {
         return;
      }
   }

   // A menu entry can't have a function key, so the window watches for it.
   if (message->what == B_KEY_DOWN && message->GetInt32("key", 0) == B_F5_KEY)
   {
      bool is_stop = (message->GetInt32("modifiers", 0) & B_SHIFT_KEY) != 0;
      after_entries([&build = studio_.build(), is_stop] { is_stop ? build.stop_build() : build.build_and_debug(); });
      return;
   }

   BWindow::DispatchMessage(message, target);
}

void PageWindow::start_again()
{
   openings_ = studio_.openings();
   view_->RemoveSelf();
   delete view_;
   view_ = new NodeView(dispatch_);
   place_->AddChild(view_);
   refresh();
}

void PageWindow::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   // An answer to a question that one of the page's controls asked.
   case kRunTask:
      run_task(*message);
      break;

   case kRefresh:
      is_refresh_due_ = false;
      refresh();
      break;

   case kComeToFront:
      if (!is_open_)
      {
         is_open_ = true;
         refresh();
         Show();
      }

      Activate();
      break;

   case kMenuUsed:
      if (std::function<void()> click = page_menus_.click_of(*message))
      {
         after_entries(std::move(click));
      }

      break;

   case B_UNDO:
      after_entries([&page = page_] { page.undo(); });
      break;

   case B_REDO:
      after_entries([&page = page_] { page.redo(); });
      break;

   case kSave:
   case kSavePage:
      // The main window saves, after what was typed is entered.
      view_->commit();
      dispatch_([front = on_front, main = main_, command = message->what]
      {
         front();
         main.SendMessage(command);
      });
      break;

   case kShowPage:
   case kShowProject:
   case B_SIMPLE_DATA:
   case B_REFS_RECEIVED:
      main_.SendMessage(message);
      break;

   default:
      BWindow::MessageReceived(message);
      break;
   }
}

void PageWindow::after_entries(std::function<void()> work)
{
   view_->commit();

   // The fields' entries are on their way as tasks already, so the work comes after them.
   dispatch_(std::move(work));
}

void PageWindow::MenusBeginning()
{
   // What is typed in a field is not in the page yet: undo enters it first, then takes it back.
   if (dynamic_cast<BTextView*>(CurrentFocus()) != nullptr)
   {
      undo_item_->SetEnabled(true);
   }
}

void PageWindow::MenusEnded()
{
   BAutolock guard(lock_);
   undo_item_->SetEnabled(page_.undo_label().has_value());
}

void PageWindow::WindowActivated(bool is_active)
{
   if (!is_active)
   {
      // Another window may save or read what was typed here.
      view_->commit();
      return;
   }

   if (is_open_)
   {
      dialogs::set_front(*this);
      dispatch_(on_front);
   }
}

bool PageWindow::QuitRequested()
{
   view_->commit();
   keep_place();
   is_open_ = false;
   Hide();
   dispatch_([&page = page_] { page.leave(); });

   if (on_closed)
   {
      on_closed();
   }

   return false;
}

void PageWindow::refresh_later()
{
   if (!is_refresh_due_)
   {
      is_refresh_due_ = true;
      PostMessage(kRefresh);
   }
}

void PageWindow::come_to_front()
{
   PostMessage(kComeToFront);
}

void PageWindow::say(const std::string& line)
{
   status_->say(line);
}

bool PageWindow::is_open() const
{
   return is_open_;
}

void PageWindow::end()
{
   if (Lock())
   {
      {
         BAutolock guard(lock_);

         if (is_open_)
         {
            keep_place();
         }
      }

      Quit();
   }
}

void PageWindow::refresh()
{
   std::string game = studio_.name();
   SetTitle(message(page_.title(), page_.dirty() ? " *" : "", game.empty() ? "" : " - ", game).c_str());
   save_item_->SetEnabled(page_.dirty());
   save_all_item_->SetEnabled(studio_.dirty());

   std::optional<std::string> undo = page_.undo_label();
   std::optional<std::string> redo = page_.redo_label();
   undo_item_->SetEnabled(undo.has_value());
   redo_item_->SetEnabled(redo.has_value());
   undo_item_->SetLabel(("Undo " + undo.value_or("")).c_str());
   redo_item_->SetLabel(("Redo " + redo.value_or("")).c_str());

   Recorder::Clock::time_point start = Recorder::Clock::now();
   Node content = expanded(page_.view());
   Recorder::Clock::time_point built = Recorder::Clock::now();
   view_->show(content);
   studio_.recorder().note(page_.id(), built - start, Recorder::Clock::now() - built);
   page_menus_.show(page_.menus());
}

void PageWindow::keep_place()
{
   BRect frame = Frame();
   keep_window_place(studio_.settings(), page_.id(),
                     {static_cast<int>(frame.left), static_cast<int>(frame.top), frame.IntegerWidth(),
                      frame.IntegerHeight()});
}

void PageWindow::take_place()
{
   BRect screen = BScreen(this).Frame();

   if (std::optional<WindowPlace> place = window_place(studio_.settings(), page_.id()))
   {
      MoveTo(static_cast<float>(place->left), static_cast<float>(place->top));
      ResizeTo(static_cast<float>(place->width), static_cast<float>(place->height));
   }
   else
   {
      float unit = be_plain_font->StringWidth("m");
      auto found = std::ranges::find_if(studio_.pages(), [this](const auto& page) { return page.get() == &page_; });
      BPoint corner = first_corner(screen, static_cast<int32>(found - studio_.pages().begin()) + 1);
      ResizeTo(std::min(kStartWidth * unit, screen.right - corner.x),
               std::min(kStartHeight * unit, screen.bottom - corner.y));
      MoveTo(corner);
   }

   MoveOnScreen(B_MOVE_IF_PARTIALLY_OFFSCREEN);
}

} // namespace jasper::app
