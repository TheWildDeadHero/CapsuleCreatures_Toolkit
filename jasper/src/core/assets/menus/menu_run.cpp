/// @file
/// See menu_run.h.
#include "assets/menus/menu_run.h"

#include <algorithm>

#include "assets/animation/affine_math.h"
#include "assets/boxes/box_picture.h"
#include "assets/boxes/box_style.h"
#include "assets/menus/menu.h"
#include "assets/menus/menu_preview.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kHalf = 2;

/// @name The arrows of a list, in pixels
///@{
constexpr int kArrowWidth = 7;
constexpr int kArrowRows = 4;
constexpr int kArrowGap = 1;
///@}

int tiles_for(int pixels)
{
   return (pixels + box_limits::kTile - 1) / box_limits::kTile;
}

/// The pixels of the widest option.
int widest(const CompiledFont& font, const std::vector<CodePage::Codes>& items)
{
   int most = 0;
   std::ranges::for_each(items, [&](const CodePage::Codes& item) { most = std::max(most, line_width(font, item)); });
   return most;
}

/// Moves a list's arrows up and down.
class Bounce
{
public:
   explicit Bounce(const menu_styles::Numbers& style) :
      speed_(style.at("arrow_speed")), amplitude_(style.at("arrow_amplitude"))
   {
   }

   const MenuArrows& state() const
   {
      return state_;
   }

   void update(int scroll, int last_scroll)
   {
      if (!is_started_)
      {
         // The first frame starts them; they show from the next one on.
         is_started_ = true;
         return;
      }

      state_ = {scroll != 0, scroll != last_scroll, shift(up_phase_), shift(down_phase_)};
      up_phase_ = (up_phase_ + speed_) % kTurn;

      // The lower one runs backwards.
      down_phase_ = (down_phase_ - speed_ + kTurn) % kTurn;
   }

private:
   static constexpr int kTurn = 256;

   int shift(int phase) const
   {
      constexpr int kSineDivisor = 64;
      return affine_math::sine(phase * (affine_math::kWordValues / kTurn)) / kSineDivisor * amplitude_ / kTurn;
   }

   int speed_;
   int amplitude_;
   int up_phase_ = 0;
   int down_phase_ = 0;
   bool is_started_ = false;
   MenuArrows state_;
};

MenuOptions options_of(const json::Object& style, const MenuPreview& preview,
                       const std::vector<CodePage::Codes>& items, const CompiledFont& font)
{
   MenuOptions options = {items, preview.cursor, preview.can_cancel};

   if (preview.kind == MenuPreview::kList)
   {
      options.shown = preview.shown;
   }
   else if (preview.kind == MenuPreview::kGrid)
   {
      int fitted = tiles_for(menu_styles::numbers(style)["option_x"] + widest(font, items)) * box_limits::kTile;
      options.columns = std::max(preview.columns, 1);
      options.option_width = preview.option_width != 0 ? preview.option_width : fitted;
   }

   return options;
}

/// The style with the window at the preview's place and, if asked, as large as its options.
json::Object fitted_style(const json::Object& style, const MenuPreview& preview, const MenuOptions& options,
                          const CompiledFont& font)
{
   json::Object fitted = style;
   json::Object& window = fitted.child_or_new(box_settings::kWindow);

   if (preview.x)
   {
      window.set("x", *preview.x);
   }

   if (preview.y)
   {
      window.set("y", *preview.y);
   }

   auto count = static_cast<int>(options.items.size());

   if (!preview.is_fitted || count == 0)
   {
      return fitted;
   }

   menu_styles::Numbers n = menu_styles::numbers(style);
   bool is_list = options.columns == 1 && options.shown > 0 && options.shown < count;
   int rows = is_list ? options.shown : (count + options.columns - 1) / options.columns;
   int across = n["option_x"] + (options.columns > 1 ? options.option_width * options.columns
                                                     : widest(font, options.items));
   int down = n["top"] + rows * std::max(n["row_height"], font.line_height);
   window.set("width", std::max(1, tiles_for(across)));
   window.set("height", std::max(1, tiles_for(down)));
   return fitted;
}

void draw_arrow(PixelImage& image, int middle, int top, bool is_up, Rgb color)
{
   for (int row = 0; row < kArrowRows; row++)
   {
      int half = std::min(is_up ? row : kArrowRows - 1 - row, kArrowWidth / kHalf);

      for (int x = middle - half; x <= middle + half; x++)
      {
         box_picture::put(image, x, top + row, color);
      }
   }
}

} // namespace

MenuRun MenuRun::of(const json::Object& style, const CompiledFont& font, const std::vector<CodePage::Codes>& items,
                    const std::filesystem::path& folder, const text_picture::StandIns& placeholders)
{
   constexpr int kFramesAfterAnswer = 1;
   MenuPreview preview = MenuPreview::of(style);
   MenuOptions options = options_of(style, preview, items, font);
   menu_styles::Numbers numbers = menu_styles::numbers(style);
   MenuRun run;
   run.style = fitted_style(style, preview, options, font);

   TextWindow window(box_style::settings(run.style, folder), font, {}, placeholders);
   run.width = window.width();
   run.height = window.height();

   int frame = 0;
   Menu menu(window, numbers, std::move(options), [&](const std::string& what, int sound)
   {
      run.events.push_back({frame, message("sound ", sound, " (", what, ")")});
   });
   std::optional<Bounce> bounce;

   if (menu.is_list() && numbers[menu_styles::kArrowSprite] != 0)
   {
      bounce.emplace(numbers);
   }

   auto keep = [&]
   {
      bool is_same = !run.frames.empty() && window.pixels() == *run.frames.back();
      TypingRun::Pixels pixels = is_same ? run.frames.back()
                                         : std::make_shared<const TextWindow::Pixels>(window.pixels());
      run.frames.push_back(std::move(pixels));
      run.cursors.push_back(menu.cursor());
      run.scrolls.push_back(menu.scroll());

      if (bounce)
      {
         run.arrows.push_back(bounce->state());
      }
   };

   PadReader pad(preview.repeat_start, preview.repeat_every);
   std::vector<int> keys = menu_keys::parse(preview.script, kMostFrames);
   int after = 0;
   keep();

   while (frame < static_cast<int>(keys.size()) && after <= kFramesAfterAnswer)
   {
      PadFrame now = pad.read(keys[static_cast<size_t>(frame)]);
      frame++;

      if (run.answer)
      {
         after++;
      }
      else if (int given = menu.update(now); given != Menu::kNothing)
      {
         run.answer = {given, frame};
         run.events.push_back({frame, given == Menu::kCancel ? "cancel" : message("chose option ", given)});
      }

      if (bounce)
      {
         bounce->update(menu.scroll(), menu.count() - menu.shown());
      }

      keep();
   }

   return run;
}

PixelImage MenuRun::draw(int frame, const std::filesystem::path& folder) const
{
   auto at = static_cast<size_t>(std::clamp(frame, 0, static_cast<int>(frames.size()) - 1));
   PixelImage image = box_picture::draw(style, folder, box_picture::WindowPixels{width, height, *frames[at]});

   if (arrows.empty())
   {
      return image;
   }

   const MenuArrows& shown = arrows[at];
   TextPens pens = box_style::pens(style);
   Rgb ink = pens.color(pens.ink);
   int middle = box_style::window(style, "x") * box_limits::kTile + width / kHalf;
   int top = box_style::window(style, "y") * box_limits::kTile;

   if (shown.has_up)
   {
      draw_arrow(image, middle, top - kArrowGap - kArrowRows + shown.up_shift, true, ink);
   }

   if (shown.has_down)
   {
      draw_arrow(image, middle, top + height + kArrowGap + shown.down_shift, false, ink);
   }

   return image;
}

std::string MenuRun::text() const
{
   std::vector<std::string> said;
   std::ranges::transform(events, std::back_inserter(said), [](const Event& event)
   {
      return message(event.frame, ": ", event.text);
   });
   return message(frames.size() - 1, " frames; ", said.empty() ? "nothing happened" : join(said, "; "));
}

} // namespace jasper
