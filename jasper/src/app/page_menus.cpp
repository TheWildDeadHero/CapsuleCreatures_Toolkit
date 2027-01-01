/// @file
/// See page_menus.h.
#include "page_menus.h"

#include <algorithm>

#include <Menu.h>
#include <SeparatorItem.h>

#include "studio_commands.h"

namespace jasper::app
{

PageMenus::PageMenus(BMenuBar& menus, int32 place) : menus_(menus), place_(place)
{
}

void PageMenus::clear()
{
   for (BMenuItem* item : items_)
   {
      menus_.RemoveItem(item);
      delete item;
   }

   items_.clear();
   shown_.clear();
   filled_ = 0;
}

void PageMenus::show(std::vector<PageMenu> menus)
{
   clicks_.clear();

   for (const PageMenu& menu : menus)
   {
      note_clicks(menu.entries);
   }

   bool is_same = std::equal(menus.begin(), menus.end(), shown_.begin(), shown_.end(),
                             [](const PageMenu& a, const PageMenu& b)
   {
      return a.title == b.title && looks_same(a.entries, b.entries);
   });

   if (is_same)
   {
      return;
   }

   clear();
   shown_ = std::move(menus);

   for (const PageMenu& page_menu : shown_)
   {
      auto* menu = new BMenu(page_menu.title.c_str());
      fill(*menu, page_menu.entries);
      items_.push_back(new BMenuItem(menu));
      menus_.AddItem(items_.back(), place_ + static_cast<int32>(items_.size()) - 1);
   }
}

std::function<void()> PageMenus::click_of(const BMessage& used) const
{
   size_t entry = static_cast<size_t>(used.GetInt32(kEntry, 0));
   return entry < clicks_.size() ? clicks_[entry] : std::function<void()>();
}

void PageMenus::note_clicks(const std::vector<MenuEntry>& entries)
{
   for (const MenuEntry& entry : entries)
   {
      if (!entry.entries.empty())
      {
         note_clicks(entry.entries);
      }
      else if (!entry.label.empty())
      {
         clicks_.push_back(entry.click);
      }
   }
}

void PageMenus::fill(BMenu& menu, const std::vector<MenuEntry>& entries)
{
   for (const MenuEntry& entry : entries)
   {
      if (entry.label.empty())
      {
         menu.AddSeparatorItem();
         continue;
      }

      BMenuItem* item;

      if (entry.entries.empty())
      {
         // The number is the entry's place in clicks_, which note_clicks() fills in the same order.
         auto* used = new BMessage(kMenuUsed);
         used->AddInt32(kEntry, filled_++);
         bool has_shift = entry.shortcut >= 'A' && entry.shortcut <= 'Z';
         item = new BMenuItem(entry.label.c_str(), used, entry.shortcut, has_shift ? B_SHIFT_KEY : 0);
      }
      else
      {
         auto* inside = new BMenu(entry.label.c_str());
         fill(*inside, entry.entries);
         item = new BMenuItem(inside);
      }

      item->SetMarked(entry.is_ticked);
      item->SetEnabled(entry.is_enabled);
      menu.AddItem(item);
   }
}

} // namespace jasper::app
