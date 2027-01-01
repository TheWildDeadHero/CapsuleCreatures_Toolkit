/// @file
/// See text_window.h.
#include "assets/boxes/text_window.h"

#include <algorithm>
#include <climits>

#include "assets/boxes/box_settings.h"
#include "compilers/assets/text_box_compiler.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kBlinkFrames = 16;             ///< Frames a blinking arrow stays on, and off.
constexpr int kMaxCodesPerFrame = 4096;      ///< Codes read in a frame before it ends anyway.

} // namespace

std::string WindowStorage::text() const
{
   constexpr int64_t kTileBytes = 32;
   int64_t tiles = static_cast<int64_t>(std::max(width, 0)) * std::max(height, 0);
   return message(tiles, " tiles, ", tiles * kTileBytes, " bytes (TileBuffer<", width, ", ", height, ">)");
}

TextWindow::TextWindow(TextWindowSettings settings, const CompiledFont& font, Fonts fonts,
                       text_picture::StandIns placeholders, int sound_frames) :
   settings_(std::move(settings)), font_(font), fonts_(std::move(fonts)), placeholders_(std::move(placeholders)),
   sound_frames_(std::max(0, sound_frames)), glyphs_(&font), start_x_(settings_.left), start_y_(settings_.top),
   ink_(settings_.ink), shadow_(settings_.shadow), background_(settings_.background)
{
   int columns = std::max(0, settings_.width);
   int rows = std::max(0, settings_.height);

   if (static_cast<int64_t>(columns) * rows > box_limits::kMaxTiles)
   {
      // Only the rows for which there are tiles.
      rows = box_limits::kMaxTiles / columns;
   }

   width_ = columns * box_limits::kTile;
   height_ = rows * box_limits::kTile;
   pixels_.resize(static_cast<size_t>(width_ * height_));
   clear_all();
}

int TextWindow::width() const
{
   return width_;
}

int TextWindow::height() const
{
   return height_;
}

const TextWindow::Pixels& TextWindow::pixels() const
{
   return pixels_;
}

int TextWindow::paper() const
{
   return settings_.background;
}

int TextWindow::timer() const
{
   return timer_;
}

int TextWindow::lead() const
{
   return lead_;
}

TypingMode TextWindow::typing() const
{
   return settings_.typing;
}

const std::vector<TextSound>& TextWindow::sounds() const
{
   return sounds_;
}

bool TextWindow::is_busy() const
{
   return !pixels_.empty() && (source_ != nullptr || pause_ != WindowPause::None);
}

bool TextWindow::is_waiting() const
{
   return !pixels_.empty() && (has_arrow() || pause_ == WindowPause::Button);
}

bool TextWindow::is_reading() const
{
   return source_ != nullptr && pause_ == WindowPause::None;
}

bool TextWindow::has_arrow() const
{
   return pause_ == WindowPause::Prompt || pause_ == WindowPause::Page || pause_ == WindowPause::Scroll;
}

// -- typing -----------------------------------------------------------------------------------------------------------

void TextWindow::print(CodePage::Codes codes)
{
   if (pixels_.empty())
   {
      return;
   }

   ink_ = settings_.ink;
   shadow_ = settings_.shadow;
   background_ = settings_.background;
   start_x_ = settings_.left;
   start_y_ = settings_.top;
   min_spacing_ = 0;
   clear_all();

   source_ = std::make_shared<const CodePage::Codes>(std::move(codes));
   place_ = 0;
   resume_ = {};
   pause_ = WindowPause::None;
   timer_ = 0;
   lead_ = settings_.lead_frames;
   is_sped_up_ = false;
   glyphs_ = &font_;
   arrow_step_ = 0;
   arrow_wait_ = 0;
   is_instant_ = settings_.typing == TypingMode::Interval && settings_.frames_per_char == 0;

   if (is_instant_)
   {
      type(true);
   }
}

void TextWindow::update(bool is_pressed, bool is_held)
{
   if (pixels_.empty())
   {
      return;
   }

   sound_frame_++;
   sound_left_ = std::max(0, sound_left_ - 1);

   if (settings_.typing == TypingMode::Counter)
   {
      counter_frame(is_pressed, is_held);
      return;
   }

   bool did_sound_end = interval_pause(is_pressed);

   if (!is_reading() || did_sound_end)
   {
      return;
   }

   if (is_instant_ || is_held)
   {
      type(true);
   }
   else if (timer_ > 0)
   {
      timer_--;
   }
   else
   {
      type(false);
      timer_ = std::max(settings_.frames_per_char - 1, 0);
   }
}

bool TextWindow::interval_pause(bool is_pressed)
{
   switch (pause_)
   {
   case WindowPause::None:
      break;

   case WindowPause::Prompt:
   case WindowPause::Page:
   case WindowPause::Scroll:
      wait_with_arrow(is_pressed);
      break;

   case WindowPause::Button:
      pause_ = is_pressed ? WindowPause::None : pause_;
      break;

   case WindowPause::Scrolling:
      scroll_pixels();

      if (scrolled_ >= font_.line_height)
      {
         pause_ = WindowPause::None;
         pen_x_ = start_x_;
      }

      break;

   case WindowPause::Frames:
      frames_ = std::max(0, frames_ - 1);
      pause_ = frames_ == 0 ? WindowPause::None : pause_;
      break;

   case WindowPause::Sound:
      if (sound_left_ == 0)
      {
         pause_ = WindowPause::None;
         return true;
      }

      break;
   }

   return false;
}

void TextWindow::counter_frame(bool is_pressed, bool is_held)
{
   if (lead_ > 0)
   {
      lead_--;
      return;
   }

   bool is_rushing = settings_.speedup == SpeedupMode::Rest && is_held;

   for (int reads = 0; reads < kMaxCodesPerFrame; reads++)
   {
      if (pause_ != WindowPause::None)
      {
         counter_pause(is_pressed);
         return;
      }

      if (source_ == nullptr || counts(is_pressed, is_held, is_rushing))
      {
         return;
      }

      int code = code_at();

      // Going into and out of a placeholder's text takes no time.
      if (code == text_format::kEnd && resume_.source != nullptr)
      {
         end_or_resume();
         continue;
      }

      if (is_field())
      {
         expand();
         continue;
      }

      timer_ = settings_.char_delay;

      if (code == text_format::kEnd)
      {
         end_or_resume();
         return;
      }

      if (does_counted_code_end_frame(code, is_rushing))
      {
         return;
      }
   }
}

void TextWindow::counter_pause(bool is_pressed)
{
   bool is_over = false;

   switch (pause_)
   {
   case WindowPause::Frames:
      is_over = frames_ == 0;
      frames_ = std::max(0, frames_ - 1);
      break;

   case WindowPause::Button:
      is_over = is_pressed;
      break;

   case WindowPause::Scrolling:
      is_over = scroll_pixels();
      break;

   case WindowPause::Sound:
      is_over = sound_left_ == 0;
      break;

   default:
      wait_with_arrow(is_pressed);
      break;
   }

   if (is_over)
   {
      pause_ = WindowPause::None;
   }
}

bool TextWindow::counts(bool is_pressed, bool is_held, bool is_rushing)
{
   bool is_per_frame = settings_.speedup == SpeedupMode::PerFrame;

   if (is_per_frame && is_held && is_sped_up_)
   {
      timer_ = 0;
   }

   if (timer_ == 0 || settings_.char_delay == 0 || is_rushing)
   {
      return false;
   }

   timer_--;

   if (is_per_frame && is_pressed)
   {
      is_sped_up_ = true;
      timer_ = 0;
   }

   return true;
}

bool TextWindow::does_counted_code_end_frame(int code, bool is_rushing)
{
   if (code == text_format::kControl || code == text_format::kPlaceholder)
   {
      bool is_drawn = read_escape(code);

      if (pause_ == WindowPause::Button || pause_ == WindowPause::Scroll || pause_ == WindowPause::Sound)
      {
         blink_ = 0;
         return true;
      }

      return is_drawn && !is_rushing;
   }

   place_++;

   switch (code)
   {
   case text_format::kNewline:
      new_line();
      return false;

   case text_format::kPrompt:
   case text_format::kPageBreak:
      pause_ = code == text_format::kPrompt ? WindowPause::Prompt : WindowPause::Page;
      blink_ = 0;
      return true;

   default:
      type_glyph(code);
      return !is_rushing;
   }
}

void TextWindow::type(bool all)
{
   while (is_reading())
   {
      int code = code_at();

      if (code == text_format::kEnd)
      {
         if (!end_or_resume())
         {
            return;
         }
      }
      else if (is_field())
      {
         expand();
      }
      else if (code == text_format::kControl || code == text_format::kPlaceholder)
      {
         if (read_escape(code) && !all)
         {
            return;
         }
      }
      else
      {
         place_++;

         if (code == text_format::kNewline)
         {
            new_line();
         }
         else if (code == text_format::kPrompt || code == text_format::kPageBreak)
         {
            pause_ = code == text_format::kPrompt ? WindowPause::Prompt : WindowPause::Page;
         }
         else
         {
            type_glyph(code);

            if (!all)
            {
               return;
            }
         }
      }
   }
}

// -- codes ------------------------------------------------------------------------------------------------------------

int TextWindow::code_at(size_t ahead) const
{
   return source_ != nullptr && place_ + ahead < source_->size() ? (*source_)[place_ + ahead] : text_format::kEnd;
}

bool TextWindow::is_field() const
{
   int name = code_at(1);
   return code_at() == text_format::kPlaceholder && name >= text_format::kFirstFieldArgument &&
          name <= text_format::kLastFieldArgument && resume_.source == nullptr;
}

void TextWindow::expand()
{
   auto text = placeholders_.find(code_at(1));
   resume_ = {source_, place_ + text_format::kEscapeHead};
   source_ = std::make_shared<const CodePage::Codes>(text != placeholders_.end() ? text->second : CodePage::Codes());
   place_ = 0;
}

bool TextWindow::end_or_resume()
{
   if (resume_.source == nullptr)
   {
      source_ = nullptr;
      return false;
   }

   source_ = resume_.source;
   place_ = resume_.place;
   resume_ = {};
   return true;
}

bool TextWindow::read_escape(int code)
{
   bool is_drawn = code == text_format::kControl && code_at(1) != text_format::kEnd && control();
   place_ += escape_length();
   return is_drawn;
}

size_t TextWindow::escape_length() const
{
   if (code_at(1) == text_format::kEnd)
   {
      return 1;
   }

   size_t length = code_at() == text_format::kControl ? text_format::length_at(*source_, place_)
                                                      : text_format::kEscapeHead;

   for (size_t i = text_format::kEscapeHead; i < length; i++)
   {
      if (code_at(i) == text_format::kEnd)
      {
         // Cut short: it stops at the end code.
         return i;
      }
   }

   return length;
}

bool TextWindow::control()
{
   int given = code_at(text_format::kEscapeHead);
   int second = code_at(text_format::kEscapeHead + 1);
   int third = code_at(text_format::kEscapeHead + 1 + 1);
   std::string name = text_format::control_name(code_at(1));

   if (name == "color")
   {
      ink_ = given;
   }
   else if (name == "highlight")
   {
      background_ = given;
   }
   else if (name == "shadow")
   {
      shadow_ = given;
   }
   else if (name == "colors")
   {
      ink_ = given;
      background_ = second;
      shadow_ = third;
   }
   else if (name == "pause" && !is_instant_)
   {
      frames_ = given;
      pause_ = WindowPause::Frames;
      timer_ = 0;
   }
   else if (name == "wait_button")
   {
      pause_ = WindowPause::Button;
   }
   else if (name == "wait_se")
   {
      pause_ = WindowPause::Sound;
   }
   else if (name == "scroll")
   {
      pause_ = WindowPause::Scroll;
   }
   else if (name == "shift_right" || name == "skip_to")
   {
      pen_x_ = start_x_ + given;
   }
   else if (name == "shift_down")
   {
      line_y_ = start_y_ + given;
   }
   else if (name == "fill")
   {
      fill_rect(0, 0, width_, height_, background_);
      pen_x_ = start_x_;
      line_y_ = start_y_;
      line_ = 0;
   }
   else if (name == "clear")
   {
      return clear_to(pen_x_ + given);
   }
   else if (name == "clear_to")
   {
      return clear_to(start_x_ + given);
   }
   else if (name == "min_spacing")
   {
      min_spacing_ = given;
   }
   else if (name == "font")
   {
      if (auto font = fonts_.find(given); font != fonts_.end() && font->second != nullptr)
      {
         glyphs_ = font->second.get();
      }
   }
   else if (name == "reset_font")
   {
      glyphs_ = &font_;
   }
   else if (name == "se" || name == "bgm")
   {
      play(name, given | second << CHAR_BIT);
   }
   else if (name == "pause_music" || name == "resume_music")
   {
      play(name, 0);
   }

   return false;
}

void TextWindow::play(const std::string& name, int argument)
{
   sounds_.push_back({sound_frame_, name, argument});

   if (name == "se")
   {
      sound_left_ = sound_frames_;
   }
}

bool TextWindow::clear_to(int x)
{
   if (x <= pen_x_)
   {
      return false;
   }

   clear_span(x - pen_x_);
   pen_x_ = x;
   return true;
}

void TextWindow::new_line()
{
   pen_x_ = start_x_;

   if (line_ + 1 < settings_.lines)
   {
      line_++;
      line_y_ += font_.line_height;
      return;
   }

   pause_ = WindowPause::Scrolling;
   scrolled_ = 0;
}

bool TextWindow::scroll_pixels()
{
   int left = font_.line_height - scrolled_;

   if (left <= 0)
   {
      return true;
   }

   int step = settings_.scroll_speed == 0 || settings_.scroll_speed > left ? left : settings_.scroll_speed;
   auto kept = static_cast<ptrdiff_t>(std::max(0, height_ - step)) * width_;
   std::copy(pixels_.end() - kept, pixels_.end(), pixels_.begin());
   std::fill(pixels_.begin() + kept, pixels_.end(), static_cast<uint8_t>(background_));
   scrolled_ += step;
   return false;
}

// -- waiting ----------------------------------------------------------------------------------------------------------

void TextWindow::wait_with_arrow(bool is_pressed)
{
   if (settings_.picture)
   {
      step_picture(*settings_.picture);
   }
   else
   {
      constexpr int kBlinkPhases = 2;
      blink_ = (blink_ + 1) & UINT8_MAX;
      show_arrow(blink_ / kBlinkFrames % kBlinkPhases == 0);
   }

   if (!is_pressed)
   {
      return;
   }

   if (settings_.picture)
   {
      erase_picture(*settings_.picture);
      arrow_step_ = 0;
      arrow_wait_ = 0;
   }
   else
   {
      show_arrow(false);
   }

   if (pause_ == WindowPause::Page)
   {
      clear_all();
   }
   else if (pause_ == WindowPause::Scroll)
   {
      scrolled_ = 0;
      pen_x_ = start_x_;
   }

   pause_ = pause_ == WindowPause::Scroll ? WindowPause::Scrolling : WindowPause::None;
   blink_ = 0;
}

void TextWindow::show_arrow(bool is_on)
{
   if (settings_.arrow == text_format::kEnd || is_on == is_arrow_shown_)
   {
      return;
   }

   int across = text_picture::advance(font_, settings_.arrow);
   int x = width_ - across - settings_.left;
   fill_rect(x, line_y_, across, font_.cell_h, background_);

   if (is_on)
   {
      draw_glyph(font_, settings_.arrow, x, line_y_);
   }

   is_arrow_shown_ = is_on;
}

void TextWindow::step_picture(const CompiledArrow& arrow)
{
   constexpr int kPixelBits = 4;
   constexpr uint32_t kPixelMask = 0xF;

   if (arrow_wait_ > 0)
   {
      arrow_wait_--;
      return;
   }

   fill_rect(pen_x_, line_y_, text_boxes::kArrowWidth, arrow.height, background_);
   auto first = static_cast<size_t>(arrow.steps[arrow_step_ % arrow.steps.size()]);

   for (int y = 0; y < arrow.height && first + static_cast<size_t>(y) < arrow.rows.size(); y++)
   {
      for (int x = 0; x < text_boxes::kArrowWidth; x++)
      {
         uint32_t entry = arrow.rows[first + static_cast<size_t>(y)] >> (x * kPixelBits) & kPixelMask;

         if (entry != 0)
         {
            put(pen_x_ + x, line_y_ + y, static_cast<int>(entry));
         }
      }
   }

   is_arrow_shown_ = true;
   arrow_wait_ = arrow.delay;
   arrow_step_ = (arrow_step_ + 1) % arrow.steps.size();
}

void TextWindow::erase_picture(const CompiledArrow& arrow)
{
   if (is_arrow_shown_)
   {
      fill_rect(pen_x_, line_y_, text_boxes::kArrowWidth, arrow.height, background_);
   }

   is_arrow_shown_ = false;
}

// -- what menus draw with ---------------------------------------------------------------------------------------------

void TextWindow::print_at(int x, int y, CodePage::Codes codes)
{
   if (pixels_.empty())
   {
      return;
   }

   Text kept_source = source_;
   size_t kept_place = place_;
   Resume kept_resume = resume_;
   WindowPause kept_pause = pause_;

   glyphs_ = &font_;
   start_x_ = pen_x_ = x;
   start_y_ = line_y_ = y;
   min_spacing_ = 0;
   source_ = std::make_shared<const CodePage::Codes>(std::move(codes));
   place_ = 0;
   resume_ = {};
   pause_ = WindowPause::None;

   while (source_ != nullptr)
   {
      int code = code_at();

      if (code == text_format::kEnd)
      {
         end_or_resume();
      }
      else if (is_field())
      {
         expand();
      }
      else if (code == text_format::kControl || code == text_format::kPlaceholder)
      {
         // Nothing types here, so nothing waits.
         read_escape(code);
         pause_ = WindowPause::None;
      }
      else
      {
         place_++;

         if (code == text_format::kNewline)
         {
            pen_x_ = x;
            line_y_ += font_.line_height;
         }
         else if (code != text_format::kPrompt && code != text_format::kPageBreak)
         {
            type_glyph(code);
         }
      }
   }

   glyphs_ = &font_;
   source_ = kept_source;
   place_ = kept_place;
   resume_ = kept_resume;
   pause_ = kept_pause;
}

void TextWindow::fill_rect(int left, int top, int w, int h, int entry)
{
   int first = std::max(0, left);
   int end = std::min(width_, left + w);

   for (int y = std::max(0, top); y < std::min(height_, top + h) && first < end; y++)
   {
      std::fill_n(pixels_.begin() + static_cast<ptrdiff_t>(y) * width_ + first, end - first,
                  static_cast<uint8_t>(entry));
   }
}

// -- pixels -----------------------------------------------------------------------------------------------------------

void TextWindow::put(int x, int y, int entry)
{
   if (x >= 0 && x < width_ && y >= 0 && y < height_)
   {
      pixels_[static_cast<size_t>(y * width_ + x)] = static_cast<uint8_t>(entry);
   }
}

void TextWindow::type_glyph(int code)
{
   draw_glyph(*glyphs_, code, pen_x_, line_y_);

   if (min_spacing_ == 0)
   {
      pen_x_ += text_picture::advance(*glyphs_, code);
      return;
   }

   int across = text_picture::glyph_width(*glyphs_, code);
   pen_x_ += across;
   clear_to(pen_x_ + min_spacing_ - across);
}

void TextWindow::draw_glyph(const CompiledFont& from, int code, int left, int top)
{
   int y = top;

   for (const std::vector<int>& row : text_picture::drawn_pixels(from, code))
   {
      int x = left;

      for (int pixel : row)
      {
         if (int entry = text_picture::glyph_entry(pixel, ink_, shadow_, background_); entry != 0)
         {
            put(x, y, entry);
         }

         x++;
      }

      y++;
   }
}

void TextWindow::clear_span(int across)
{
   if (background_ != 0)
   {
      fill_rect(pen_x_, line_y_, across, text_picture::glyph_rows(*glyphs_), background_);
   }
}

void TextWindow::clear_all()
{
   std::ranges::fill(pixels_, static_cast<uint8_t>(background_));
   pen_x_ = start_x_;
   line_y_ = start_y_;
   line_ = 0;
   is_arrow_shown_ = false;
}

} // namespace jasper
