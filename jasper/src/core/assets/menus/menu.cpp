/// @file
/// See menu.h.
#include "assets/menus/menu.h"

#include <algorithm>

#include "game_text/text_format.h"

namespace jasper
{

namespace
{

constexpr int kMostItems = 64;

/// @name Numbers of a style's words
///@{
constexpr int kWrapAlways = 1;
constexpr int kWrapAbove = 2;
constexpr int kMoveRepeated = 1;
constexpr int kSoundAlways = 1;
constexpr int kEveryKey = 1;
///@}

int bit(const char* key)
{
   return menu_keys::bits({key});
}

const int kUp = bit("UP");
const int kDown = bit("DOWN");
const int kLeft = bit("LEFT");
const int kRight = bit("RIGHT");
const int kAccept = bit("A");

} // namespace

Menu::Menu(TextWindow& window, menu_styles::Numbers style, MenuOptions options, Play play) :
   window_(window), style_(std::move(style)), play_(std::move(play)), items_(std::move(options.items)),
   columns_(std::max(options.columns, 1)), option_width_(columns_ > 1 ? options.option_width : 0),
   can_cancel_(options.can_cancel), delay_(number("input_delay"))
{
   items_.resize(std::min<size_t>(items_.size(), kMostItems));
   shown_ = columns_ == 1 && options.shown > 0 && options.shown < count() ? options.shown : count();
   cursor_ = options.cursor < (is_list() ? shown_ : count()) ? options.cursor : 0;
   does_wrap_ = columns_ == 1 && !is_list() &&
                (number("wrap") == kWrapAlways || (number("wrap") == kWrapAbove && count() > number("wrap_above")));
   draw_items();
   draw_cursor();

   if (is_list())
   {
      sound("open");
   }
}

int Menu::count() const
{
   return static_cast<int>(items_.size());
}

int Menu::shown() const
{
   return shown_;
}

int Menu::cursor() const
{
   return cursor_;
}

int Menu::scroll() const
{
   return scroll_;
}

bool Menu::is_list() const
{
   return columns_ == 1 && shown_ < count();
}

int Menu::number(const char* setting) const
{
   return style_.at(setting);
}

int Menu::update(const PadFrame& keys)
{
   if (delay_ > 0)
   {
      delay_--;
      return kNothing;
   }

   int moves = number("move_keys") == kMoveRepeated ? keys.repeated : keys.pressed;

   if (number("order") == kEveryKey)
   {
      // Each key acts in turn; only an answer ends the frame.
      if ((moves & kUp) != 0)
      {
         move(0, -1);
      }

      if ((moves & kDown) != 0)
      {
         move(0, 1);
      }

      return answer(keys).value_or(kNothing);
   }

   if (std::optional<int> given = answer(keys))
   {
      return *given;
   }

   if ((moves & (kUp | kDown)) != 0)
   {
      move(0, (moves & kUp) != 0 ? -1 : 1);
   }
   else if (columns_ > 1 && (moves & (kLeft | kRight)) != 0)
   {
      move((moves & kLeft) != 0 ? -1 : 1, 0);
   }

   return kNothing;
}

std::optional<int> Menu::answer(const PadFrame& keys)
{
   if ((keys.pressed & kAccept) != 0)
   {
      sound("choose");
      return cursor_;
   }

   if ((keys.pressed & number(menu_styles::kCancelKeys)) == 0)
   {
      return std::nullopt;
   }

   if (!can_cancel_)
   {
      return kNothing;
   }

   sound("cancel");
   return kCancel;
}

void Menu::move(int across, int along)
{
   bool did_move = columns_ > 1 ? grid_step(across, along) : step(along > 0);

   if (did_move || (number("move_sound") == kSoundAlways && !is_list()))
   {
      sound("move");
   }
}

bool Menu::step(bool is_down)
{
   int old = cursor_;

   if (is_list())
   {
      ListMove moved = list_step(is_down);

      if (moved == ListMove::Scrolled)
      {
         window_.fill_rect(0, number("top"), window_.width(), window_.height() - number("top"), window_.paper());
         draw_items();
         draw_cursor();
      }
      else if (moved == ListMove::Cursor)
      {
         erase_cursor(old);
         draw_cursor();
      }

      return moved != ListMove::None;
   }

   int next = cursor_ + (is_down ? 1 : -1);

   if (next >= 0 && next < count())
   {
      cursor_ = next;
   }
   else if (does_wrap_)
   {
      cursor_ = is_down ? 0 : count() - 1;
   }

   erase_cursor(old);

   // Drawn again even when it stayed, as the engine does.
   draw_cursor();
   return cursor_ != old;
}

Menu::ListMove Menu::list_step(bool is_down)
{
   constexpr int kHalf = 2;
   int row = cursor_ - scroll_;
   int middle = shown_ / kHalf + shown_ % kHalf;

   // While the list can scroll the cursor stops near the middle.
   int stop = shown_ == 1 ? 0 : is_down ? middle : shown_ - middle - 1;
   bool is_at_end = is_down ? scroll_ == count() - shown_ : scroll_ == 0;
   int direction = is_down ? 1 : -1;

   if (is_at_end || (is_down ? row < stop : row > stop))
   {
      if (row == (is_down ? shown_ - 1 : 0))
      {
         return ListMove::None;
      }

      cursor_ += direction;
      return ListMove::Cursor;
   }

   scroll_ += direction;
   cursor_ = scroll_ + stop;
   return ListMove::Scrolled;
}

bool Menu::grid_step(int across, int along)
{
   int old = cursor_;
   int column = cursor_ % columns_ + across;
   int row = cursor_ / columns_ + along;
   int next = cursor_;

   if (column >= 0 && column < columns_)
   {
      next += across;
   }

   if (row >= 0 && row < count() / columns_)
   {
      next += along * columns_;
   }

   if (next >= count())
   {
      return false;
   }

   cursor_ = next;
   erase_cursor(old);
   draw_cursor();
   return cursor_ != old;
}

// -- drawing ----------------------------------------------------------------------------------------------------------

Menu::Place Menu::place_of(int index, int left) const
{
   return {left + index % columns_ * option_width_, number("top") + index / columns_ * number("row_height")};
}

void Menu::draw_items()
{
   for (int i = 0; i < std::min(shown_, count() - scroll_); i++)
   {
      auto [x, y] = place_of(i, number("option_x"));
      window_.print_at(x, y, items_[static_cast<size_t>(scroll_ + i)]);
   }
}

void Menu::draw_cursor()
{
   if (number(menu_styles::kCursor) != text_format::kEnd)
   {
      auto [x, y] = place_of(cursor_ - scroll_, number("cursor_x"));
      window_.print_at(x, y, {number(menu_styles::kCursor)});
   }
}

void Menu::erase_cursor(int option)
{
   if (number(menu_styles::kCursor) != text_format::kEnd)
   {
      auto [x, y] = place_of(option - scroll_, number("cursor_x"));
      window_.fill_rect(x, y, number("cursor_width"), number("cursor_height"), window_.paper());
   }
}

void Menu::sound(const std::string& what)
{
   if (int sound = style_.at("sound_" + what); sound != 0)
   {
      play_(what, sound);
   }
}

} // namespace jasper
