/// @file
/// The Studio's main window. In the view made for Haiku it is the project's window, from which each page opens in one of
/// its own; in the Python editor's view it holds the pages too.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>

#include <Button.h>
#include <GridView.h>
#include <ListView.h>
#include <Locker.h>
#include <MenuItem.h>
#include <Window.h>

#include "page_menus.h"
#include "page_window.h"
#include "pages/studio.h"
#include "panels/node_view.h"
#include "settings/view_setting.h"
#include "status_line.h"
#include "window_host.h"

namespace jasper::app
{

/// Signature of the application.
inline constexpr const char* kSignature = "application/x-vnd.CapsuleCreatures-Studio";

/// Tells the application that the main window is about to close for good.
inline constexpr uint32 kStudioClosed = 'jEnd';

/// The main window. It owns the open game: what changes it runs in this window's thread, or with its lock held (see
/// PageWindow).
class StudioWindow : public BWindow
{
public:
   StudioWindow();
   ~StudioWindow() override;

   void DispatchMessage(BMessage* message, BHandler* target) override;
   void MessageReceived(BMessage* message) override;
   void MenusBeginning() override;
   void MenusEnded() override;
   bool QuitRequested() override;

   /// The view the user chose, or nothing before the first choice.
   std::optional<StudioView> chosen();

   /// Shows the window for the first time.
   void start(StudioView view);

private:
   void add_menus();
   void add_pages();

   /// Arranges the window for a view.
   void arrange(StudioView view);

   /// Changes the view while the program runs. The lock must not be held.
   void change_view(StudioView view);

   /// Puts the window in the middle of the screen, no larger than it, or where it stood before.
   void place();
   void keep_place();

   /// Opens a page's window, or brings it to the front.
   void open_page(StudioPage& page);

   /// Opens the windows that were open the last time.
   void open_last_pages();
   void note_open_windows();

   /// Ends the pages' windows. The lock must not be held, for they need it to end.
   void end_page_windows();

   /// Another game is open.
   void note_opened(const std::filesystem::path& file);

   /// Asks about unsaved changes first, then goes on (unless the user cancels).
   void settle_changes(std::function<void()> then);

   void add_recent_files();

   /// Saves, and tells how it went.
   /// @return whether everything was written
   bool save(const std::function<void()>& work);

   /// Marks the pages with unsaved changes in their list.
   void mark_changed_pages();

   /// Shows the page in front, the title and which menu items work, once the current message is done with.
   void refresh_later();
   void refresh();
   void show_page();
   void show_build();
   void show_page_menus();

   /// Marks the pages with unsaved changes on the buttons that open them, and opens the page the Studio brought forward.
   void show_page_buttons();

   /// Enters what was typed in the page's fields, then runs work.
   void after_entries(std::function<void()> work);
   void say(const std::string& line);

   bool is_haiku() const;

   /// Held while a window looks at the Studio. The windows' threads take it after their window's own lock.
   BLocker lock_{"studio"};
   WindowHost host_;
   Studio studio_;
   Dispatch dispatch_;
   BMenuBar* menus_;
   BListView* page_list_;
   BView* page_place_;
   BGridView* page_grid_;   ///< The buttons that open the pages.
   std::vector<BButton*> page_buttons_;
   NodeView* build_buttons_;
   NodeView* build_log_;   ///< Below the page while it is shown.

   /// The pages shown so far. Only the one in front is visible; the others keep their state.
   std::map<std::string, NodeView*> page_views_;

   /// The pages' windows made so far; a closed one is only hidden.
   std::map<std::string, PageWindow*> page_windows_;

   /// The page whose window was in front last.
   std::string front_page_;
   StudioView shown_view_ = StudioView::Haiku;
   std::unique_ptr<PageMenus> page_menus_;
   StatusLine* status_;
   BMenu* recent_menu_ = nullptr;
   BMenu* page_menu_ = nullptr;
   BMenuItem* add_world_item_ = nullptr;
   BMenuItem* save_page_item_ = nullptr;
   BMenuItem* save_item_ = nullptr;
   BMenuItem* undo_item_ = nullptr;
   BMenuItem* redo_item_ = nullptr;

   /// Whether a message to refresh is on its way.
   bool is_refresh_due_ = false;

   /// Set once the user agreed to close, so the question is not asked again.
   bool is_closing_ = false;
};

} // namespace jasper::app
