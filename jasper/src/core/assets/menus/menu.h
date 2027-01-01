/// @file
/// A menu in a window that answers to keys, frame by frame, as the engine's does.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "assets/boxes/text_window.h"
#include "assets/menus/menu_keys.h"
#include "assets/menus/menu_styles.h"

namespace jasper
{

/// What a menu offers.
struct MenuOptions
{
   std::vector<CodePage::Codes> items;   ///< The options' texts.
   int cursor = 0;                       ///< The option (or a list's row) under the cursor at first.
   bool can_cancel = true;               ///< Whether a cancel key answers.
   int columns = 1;
   int option_width = 0;                 ///< Pixels per column.
   int shown = 0;                        ///< The rows of a list on show; 0 shows all.
};

class Menu
{
public:
   /// @name Answers that are no option
   ///@{
   static constexpr int kNothing = -1;   ///< Nothing was chosen in this frame.
   static constexpr int kCancel = -2;    ///< It was canceled.
   ///@}

   /// Told what sounds: what for, and the sound's number.
   using Play = std::function<void(const std::string& what, int sound)>;

   /// Opens a menu.
   /// @param window  its window; it must outlive this
   Menu(TextWindow& window, menu_styles::Numbers style, MenuOptions options, Play play);

   /// Reads a frame's keys.
   /// @return the option chosen, kCancel or kNothing
   int update(const PadFrame& keys);

   int count() const;

   /// The options on show.
   int shown() const;

   /// The option under the cursor.
   int cursor() const;

   /// The first option on show.
   int scroll() const;

   /// Whether it scrolls.
   bool is_list() const;

private:
   /// What a move did to a list.
   enum class ListMove
   {
      None,
      Cursor,
      Scrolled,
   };

   struct Place
   {
      int x;
      int y;
   };

   int number(const char* setting) const;

   /// What an accept or cancel key answers, or nothing when none went down.
   std::optional<int> answer(const PadFrame& keys);

   void move(int across, int along);
   bool step(bool is_down);
   ListMove list_step(bool is_down);
   bool grid_step(int across, int along);

   Place place_of(int index, int left) const;
   void draw_items();
   void draw_cursor();
   void erase_cursor(int option);
   void sound(const std::string& what);

   TextWindow& window_;
   menu_styles::Numbers style_;
   Play play_;
   std::vector<CodePage::Codes> items_;
   int columns_;
   int option_width_;
   bool can_cancel_;
   int shown_;
   int cursor_;
   int scroll_ = 0;
   int delay_;
   bool does_wrap_;
};

} // namespace jasper
