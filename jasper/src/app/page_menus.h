/// @file
/// The menus a page adds to its window's menu bar.
#pragma once

#include <functional>
#include <vector>

#include <MenuBar.h>
#include <MenuItem.h>

#include "pages/studio_page.h"

namespace jasper::app
{

/// Keeps the page's menus in a menu bar up to date. Their entries send kMenuUsed to the window.
class PageMenus
{
public:
   /// @param menus  the menu bar, which must outlive this
   /// @param place  how many of the bar's own menus come before the page's
   PageMenus(BMenuBar& menus, int32 place);

   /// Shows other menus. Those that look the same stay: the user may have one open.
   void show(std::vector<PageMenu> menus);

   /// What the entry does that sent a message; may be empty.
   std::function<void()> click_of(const BMessage& used) const;

   /// Takes the menus out of the bar.
   void clear();

private:
   void fill(BMenu& menu, const std::vector<MenuEntry>& entries);
   void note_clicks(const std::vector<MenuEntry>& entries);

   BMenuBar& menus_;
   int32 place_;

   /// What the entries do, by the number their messages carry.
   std::vector<std::function<void()>> clicks_;
   std::vector<BMenuItem*> items_;
   std::vector<PageMenu> shown_;
   int32 filled_ = 0;   ///< Entries made so far.
};

} // namespace jasper::app
