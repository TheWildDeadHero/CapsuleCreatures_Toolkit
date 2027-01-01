/// @file
/// A window that types texts pixel by pixel, frame by frame, as the engine's does.
#pragma once

#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "assets/texts/text_picture.h"
#include "compilers/assets/asset_records.h"
#include "game_text/code_page.h"
#include "game_text/text_format.h"

namespace jasper
{

/// How a window times its letters, with the engine's numbers.
enum class TypingMode
{
   Interval,   ///< A letter every few frames.
   Counter,    ///< A counter runs after every code read.
};

/// What a held button does while a window types, with the engine's numbers.
enum class SpeedupMode
{
   Rest,       ///< The rest up to the next pause appears at once.
   PerFrame,   ///< A press ends the count, then a letter appears every frame.
   None,
};

/// A text window's settings as the engine takes them.
struct TextWindowSettings
{
   int width = 0;                       ///< Cells across.
   int height = 0;                      ///< Cells down.
   int left = 0;                        ///< Pixels from the left edge to a line's start.
   int top = 0;                         ///< Pixels from the top edge to the first line.
   int lines = 1;                       ///< Lines it shows.
   int ink = 0;                         ///< The letters' palette entry.
   int shadow = 0;                      ///< The shadows' palette entry.
   int background = 0;                  ///< The background's palette entry.
   int frames_per_char = 1;             ///< Frames per letter; 0 shows all at once.
   int scroll_speed = 1;                ///< Pixels a scroll moves a frame; 0 moves at once.
   int arrow = text_format::kEnd;       ///< The glyph shown while it waits; kEnd: none.
   TypingMode typing = TypingMode::Interval;
   int char_delay = 0;                  ///< Frames the counter runs after a code.
   SpeedupMode speedup = SpeedupMode::Rest;
   int lead_frames = 0;                 ///< Frames before the first code is read.
   std::optional<CompiledArrow> picture = {};   ///< Shown while it waits instead of the glyph.
};

/// The memory a game gives a window for its tiles.
struct WindowStorage
{
   int width;    ///< Cells across.
   int height;   ///< Cells down.

   /// Its size and the engine's type for it.
   std::string text() const;
};

/// What a window waits for.
enum class WindowPause
{
   None,        ///< Nothing: it types, or it is done.
   Prompt,      ///< A button, then it goes on.
   Page,        ///< A button, then it clears.
   Scroll,      ///< A button, then it scrolls a line.
   Scrolling,   ///< The end of a scroll.
   Button,      ///< A button, without an arrow.
   Frames,      ///< Some frames.
   Sound,       ///< The end of a sound.
};

/// A sound a text asks for.
struct TextSound
{
   int frame;
   std::string name;   ///< The control: se, bgm, pause_music or resume_music.
   int argument;       ///< The sound's number.
};

class TextWindow
{
public:
   using Pixels = std::vector<uint8_t>;

   /// The fonts texts can switch to, by number.
   using Fonts = std::map<int, std::shared_ptr<const CompiledFont>>;

   /// Opens a window.
   /// @param font          its font; it must outlive this
   /// @param placeholders  what placeholders stand for
   /// @param sound_frames  frames a sound effect plays
   TextWindow(TextWindowSettings settings, const CompiledFont& font, Fonts fonts = {},
              text_picture::StandIns placeholders = {}, int sound_frames = 0);

   /// @name Its size in pixels
   ///@{
   int width() const;
   int height() const;
   ///@}

   /// Its pixels: palette entries, row by row.
   const Pixels& pixels() const;

   /// The background's palette entry in its settings.
   int paper() const;

   /// Frames until the next letter.
   int timer() const;

   /// Frames left before the first code is read.
   int lead() const;
   TypingMode typing() const;

   /// The sounds asked for so far.
   const std::vector<TextSound>& sounds() const;

   /// Whether it types or waits.
   bool is_busy() const;

   /// Whether it waits for a button.
   bool is_waiting() const;

   /// Whether it reads codes now.
   bool is_reading() const;

   /// Starts a text in the cleared window.
   void print(CodePage::Codes codes);

   /// Goes on by a frame.
   /// @param is_pressed  whether a button went down
   /// @param is_held     whether one is down
   void update(bool is_pressed, bool is_held);

   /// @name What menus draw with
   ///@{

   /// Draws a text at a place, at once; the window's own text stays as it is.
   void print_at(int x, int y, CodePage::Codes codes);

   void fill_rect(int left, int top, int w, int h, int entry);
   ///@}

private:
   using Text = std::shared_ptr<const CodePage::Codes>;

   /// Where a text goes on after a placeholder's; no text: it is not in one.
   struct Resume
   {
      Text source;
      size_t place = 0;
   };

   bool has_arrow() const;

   /// Handles what a window with a fixed typing speed waits for.
   /// @return whether a sound ended this frame; the text goes on in the next one
   bool interval_pause(bool is_pressed);

   void counter_frame(bool is_pressed, bool is_held);
   void counter_pause(bool is_pressed);

   /// Runs the counter between two codes.
   /// @return whether it still ran
   bool counts(bool is_pressed, bool is_held, bool is_rushing);
   bool does_counted_code_end_frame(int code, bool is_rushing);
   void type(bool all);

   int code_at(size_t ahead = 0) const;
   bool is_field() const;
   void expand();
   bool end_or_resume();

   /// Does what a control says and goes past it.
   /// @return whether it drew as a glyph does
   bool read_escape(int code);
   size_t escape_length() const;
   bool control();
   void play(const std::string& name, int argument);
   bool clear_to(int x);
   void new_line();

   /// Scrolls by a frame's pixels.
   /// @return whether the line was scrolled already
   bool scroll_pixels();

   void wait_with_arrow(bool is_pressed);
   void show_arrow(bool is_on);
   void step_picture(const CompiledArrow& arrow);
   void erase_picture(const CompiledArrow& arrow);

   void put(int x, int y, int entry);
   void type_glyph(int code);
   void draw_glyph(const CompiledFont& from, int code, int left, int top);
   void clear_span(int across);
   void clear_all();

   TextWindowSettings settings_;
   const CompiledFont& font_;
   Fonts fonts_;
   text_picture::StandIns placeholders_;
   int sound_frames_;

   int width_;
   int height_;
   Pixels pixels_;
   std::vector<TextSound> sounds_;

   Text source_;
   size_t place_ = 0;
   Resume resume_;
   WindowPause pause_ = WindowPause::None;

   const CompiledFont* glyphs_;   ///< The font it types in now.
   int pen_x_ = 0;
   int line_y_ = 0;
   int line_ = 0;
   int start_x_;
   int start_y_;
   int min_spacing_ = 0;
   int ink_;
   int shadow_;
   int background_;

   int timer_ = 0;
   int lead_ = 0;
   int frames_ = 0;     ///< Frames a pause still takes.
   int scrolled_ = 0;   ///< Pixels of the line scrolled.
   bool is_instant_ = false;
   bool is_sped_up_ = false;

   int blink_ = 0;
   bool is_arrow_shown_ = false;
   size_t arrow_step_ = 0;
   int arrow_wait_ = 0;

   int sound_left_ = 0;
   int sound_frame_ = 0;
};

} // namespace jasper
