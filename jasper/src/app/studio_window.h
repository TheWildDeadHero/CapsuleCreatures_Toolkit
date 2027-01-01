/// @file
/// The Studio's window: its menus, the list of pages, the page in front and the status bar.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>

#include <ListView.h>
#include <MenuItem.h>
#include <MessageRunner.h>
#include <StringView.h>
#include <Window.h>

#include "pages/studio.h"
#include "panels/node_view.h"
#include "window_host.h"

namespace jasper::app
{

/// Signature of the application.
inline constexpr const char* kSignature = "application/x-vnd.CapsuleCreatures-Studio";

/// The main window. It owns the open game; everything about it runs in the window's thread.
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

   /// Puts the window in the middle of the screen, no larger than it.
   void fit_to_screen();

private:
   void add_menus();
   void add_pages();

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
   void fill_menu(BMenu& menu, const std::vector<MenuEntry>& entries);
   void note_clicks(const std::vector<MenuEntry>& entries);

   /// Enters what was typed in the page's fields, then runs work.
   void after_entries(std::function<void()> work);
   void say(const std::string& line);

   WindowHost host_;
   Studio studio_;
   Dispatch dispatch_;
   BMenuBar* menus_;
   BListView* page_list_;
   BView* page_place_;
   NodeView* build_buttons_;
   NodeView* build_log_;   ///< Below the page while it is shown.

   /// The pages shown so far. Only the one in front is visible; the others keep their state.
   std::map<std::string, NodeView*> page_views_;

   /// Entries of the page's own menus, by the number their messages carry.
   std::vector<std::function<void()>> menu_clicks_;
   std::vector<BMenuItem*> page_menus_;
   std::vector<PageMenu> shown_menus_;
   int32 filled_entries_ = 0;   ///< Entries of the page's menus made so far.
   BStringView* status_;
   std::unique_ptr<BMessageRunner> said_;   ///< Empties the status bar after a while.
   BMenu* recent_menu_ = nullptr;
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
