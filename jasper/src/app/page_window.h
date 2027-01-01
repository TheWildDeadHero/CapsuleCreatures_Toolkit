/// @file
/// A page in a window of its own: the view made for Haiku.
#pragma once

#include <functional>
#include <string>

#include <GroupView.h>
#include <Locker.h>
#include <MenuBar.h>
#include <MenuItem.h>
#include <Messenger.h>
#include <Window.h>

#include "page_menus.h"
#include "pages/studio.h"
#include "panels/node_view.h"
#include "status_line.h"

namespace jasper::app
{

/// Where a window opens the first time: each a step further, so that none hides the tab of another.
/// @param place  0 for the main window, and on for the pages
BPoint first_corner(const BRect& screen, int32 place);

/// Shows one page. Closing it only hides it, so that it comes back as it was.
///
/// The open game belongs to the main window, and every window has a thread of its own. So each window holds the Studio's
/// lock while it handles a message, and never waits for another window meanwhile. What the page's controls do goes to
/// the main window as a task.
class PageWindow : public BWindow
{
public:
   /// @param lock      held by whoever looks at the Studio
   /// @param dispatch  hands work to the main window
   PageWindow(Studio& studio, StudioPage& page, BLocker& lock, const Dispatch& dispatch, const BMessenger& main);
   ~PageWindow() override;

   void DispatchMessage(BMessage* message, BHandler* target) override;
   void MessageReceived(BMessage* message) override;
   void MenusBeginning() override;
   void MenusEnded() override;
   void WindowActivated(bool is_active) override;
   bool QuitRequested() override;

   /// @name For other threads
   ///@{
   void refresh_later();
   void come_to_front();
   void say(const std::string& line);

   /// Whether it can be seen. The Studio's lock must be held.
   bool is_open() const;

   /// Ends it, and waits for that. The Studio's lock must not be held.
   void end();
   ///@}

   std::function<void()> on_closed;   ///< Called when it was closed, with the lock held.
   std::function<void()> on_front;    ///< Called in the main window's thread when this one comes to the front.

private:
   void add_menus();
   void refresh();

   /// Keeps where the window stands.
   void keep_place();
   void take_place();

   /// Enters what was typed, then sends the main window work. By the time that runs this window may be gone.
   void after_entries(std::function<void()> work);

   /// Makes the page's controls anew after another game was opened.
   void start_again();

   Studio& studio_;
   StudioPage& page_;
   BLocker& lock_;
   Dispatch dispatch_;
   BMessenger main_;
   BMenuBar* menus_;
   BGroupView* place_;   ///< Holds the page's controls, which are made anew for another game.
   NodeView* view_;
   StatusLine* status_;
   PageMenus page_menus_;
   BMenuItem* save_item_ = nullptr;
   BMenuItem* save_all_item_ = nullptr;
   BMenuItem* undo_item_ = nullptr;
   BMenuItem* redo_item_ = nullptr;

   int openings_;   ///< The Studio's count when the controls were made.
   bool is_refresh_due_ = false;
   bool is_open_ = false;
};

} // namespace jasper::app
