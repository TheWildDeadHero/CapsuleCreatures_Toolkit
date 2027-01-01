/// @file
/// See typing_run.h.
#include "assets/boxes/typing_run.h"

#include <algorithm>

#include "text.h"

namespace jasper
{

namespace
{

constexpr int kPressAfter = 30;       ///< Frames a wait lasts before a press.
constexpr int kReleaseFrames = 1;     ///< Frames a held button is let go before the next press.

struct Buttons
{
   bool is_pressed;
   bool is_held;
};

/// The player's fingers.
class Fingers
{
public:
   explicit Fingers(const std::string& keys) :
      is_idle_(keys == TypingOptions::kNoKeys), does_hold_(keys == TypingOptions::kHold)
   {
   }

   /// @param waited  frames the window has waited
   Buttons at(const TextWindow& window, int waited)
   {
      bool is_at_wait = window.is_waiting() && waited >= kPressAfter;

      if (!does_hold_)
      {
         return {!is_idle_ && is_at_wait, !is_idle_ && is_at_wait};
      }

      if (window.is_waiting())
      {
         // Held through the text; let go for a frame before the next press.
         return {is_at_wait, waited < kPressAfter - kReleaseFrames || is_at_wait};
      }

      // One press while the text types, then held.
      bool is_pressed = !did_press_ && window.is_reading() && window.lead() == 0 &&
                        (window.timer() != 0 || window.typing() != TypingMode::Counter);
      did_press_ = did_press_ || is_pressed;
      return {is_pressed, true};
   }

private:
   bool is_idle_;
   bool does_hold_;
   bool did_press_ = false;
};

/// The codes of a control or placeholder, which the end of the text may cut short.
size_t escape_length(const CodePage::Codes& codes, size_t at)
{
   if (at + 1 >= codes.size() || codes[at + 1] == text_format::kEnd)
   {
      return 1;
   }

   size_t length = text_format::length_at(codes, at);

   for (size_t i = text_format::kEscapeHead; i < length; i++)
   {
      if (at + i >= codes.size() || codes[at + i] == text_format::kEnd)
      {
         return i;
      }
   }

   return length;
}

} // namespace

TypingRun TypingRun::of(const TextWindowSettings& settings, const CompiledFont& font, const CodePage::Codes& codes,
                        const TypingOptions& options)
{
   TextWindow window(settings, font, options.fonts, options.placeholders, options.sound_frames);
   window.print(codes);

   TypingRun run;
   run.width = window.width();
   run.height = window.height();
   run.frames.push_back(std::make_shared<const TextWindow::Pixels>(window.pixels()));

   Fingers fingers(options.keys);
   int waited = 0;
   int frame = 0;

   while (window.is_busy() && frame < options.most)
   {
      bool was_waiting = window.is_waiting();
      waited = was_waiting ? waited + 1 : 0;
      auto [is_pressed, is_held] = fingers.at(window, waited);
      window.update(is_pressed, is_held);
      frame++;
      run.keep(window, frame, is_pressed, !was_waiting);

      if (options.keys == TypingOptions::kNoKeys && window.is_waiting())
      {
         break;
      }
   }

   run.done = window.is_busy() ? std::nullopt : std::optional(frame);
   run.sounds = window.sounds();
   return run;
}

std::vector<int> TypingRun::wait_frames() const
{
   std::vector<int> found = waits;
   int last = done.value_or(static_cast<int>(frames.size()) - 1);

   if (found.empty() || found.back() != last)
   {
      found.push_back(last);
   }

   return found;
}

const TextWindow::Pixels& TypingRun::frame_at(int number) const
{
   return *frames[static_cast<size_t>(std::clamp(number, 0, static_cast<int>(frames.size()) - 1))];
}

std::string TypingRun::text() const
{
   std::vector<std::string> shown;
   std::ranges::transform(waits, std::back_inserter(shown), [](int frame) { return std::to_string(frame); });
   std::string end = done ? message("done at frame ", *done) : message("not done after ", frames.size() - 1, " frames");
   return message(end, "; waits begin at ", shown.empty() ? "none" : join(shown, ", "), "; ", drawn, " frames drew");
}

void TypingRun::keep(const TextWindow& window, int frame, bool is_pressed, bool was_typing)
{
   if (is_pressed)
   {
      presses.push_back(frame);
   }

   if (window.is_waiting() && was_typing)
   {
      waits.push_back(frame);
   }

   if (Pixels last = frames.back(); window.pixels() == *last)
   {
      frames.push_back(last);
      return;
   }

   drawn++;
   frames.push_back(std::make_shared<const TextWindow::Pixels>(window.pixels()));
}

int line_width(const CompiledFont& font, const CodePage::Codes& codes)
{
   int min_spacing = 0;
   int width = 0;
   size_t i = 0;

   while (i < codes.size() && codes[i] != text_format::kEnd && codes[i] != text_format::kNewline &&
          codes[i] != text_format::kPageBreak)
   {
      int code = codes[i];

      if (code == text_format::kControl || code == text_format::kPlaceholder)
      {
         size_t argument = i + text_format::kEscapeHead;
         int given = argument < codes.size() ? codes[argument] : text_format::kEnd;
         std::string name = code == text_format::kControl && i + 1 < codes.size()
                               ? text_format::control_name(codes[i + 1]) : "";
         width = name == "clear"      ? width + given
                 : name == "skip_to"  ? given
                 : name == "clear_to" ? std::max(given, width) : width;
         min_spacing = name == "min_spacing" ? given : min_spacing;
         i += escape_length(codes, i);
         continue;
      }

      if (code >= font.first && code < font.first + static_cast<int>(font.widths.size()))
      {
         // A least spacing takes the place of the space between letters.
         width += text_picture::pen_after(font, code, min_spacing);
      }

      i++;
   }

   return width;
}

} // namespace jasper
