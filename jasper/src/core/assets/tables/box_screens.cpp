/// @file
/// See box_screens.h.
#include "assets/tables/box_screens.h"

#include <algorithm>
#include <array>
#include <deque>
#include <string>

#include "assets/texts/text_pens.h"
#include "game_text/text_format.h"

namespace jasper::box_screens
{

namespace
{

/// Pixels around the text.
constexpr int kMargin = 4;

/// The controls that still hold after the line they are in.
constexpr std::array<std::string_view, 5> kKeptControls = {"color", "highlight", "shadow", "colors", "min_spacing"};

/// Codes shown together.
struct Part
{
   CodePage::Codes codes;
   bool stays;   ///< Whether they still hold when their line is gone.
};

using Line = std::vector<Part>;

/// The lines of a box while a text runs through it.
class Box
{
public:
   explicit Box(size_t height) :
      height_(height)
   {
   }

   void add(CodePage::Codes codes, bool stays)
   {
      shown_.back().push_back({std::move(codes), stays});
   }

   /// Notes what the box shows now.
   void keep()
   {
      CodePage::Codes screen;

      for (size_t i = 0; i < shown_.size(); i++)
      {
         if (i > 0)
         {
            screen.push_back(text_format::kNewline);
         }

         for (const Part& part : shown_[i])
         {
            screen.insert(screen.end(), part.codes.begin(), part.codes.end());
         }
      }

      screens.push_back(std::move(screen));
   }

   void next_line()
   {
      if (shown_.size() == height_)
      {
         // What scrolls away was there first; its colors still hold.
         keep();
         Line kept = staying({shown_.front()});
         shown_.pop_front();

         if (shown_.empty())
         {
            shown_.push_back(std::move(kept));
            return;
         }

         shown_.front().insert(shown_.front().begin(), kept.begin(), kept.end());
      }

      shown_.emplace_back();
   }

   void clear()
   {
      shown_ = {staying(shown_)};
   }

   std::vector<CodePage::Codes> screens;

private:
   static Line staying(const std::deque<Line>& lines)
   {
      Line kept;

      for (const Line& line : lines)
      {
         std::ranges::copy_if(line, std::back_inserter(kept), &Part::stays);
      }

      return kept;
   }

   size_t height_;
   std::deque<Line> shown_ = std::deque<Line>(1);
};

void apply_control(Box& box, const CodePage::Codes& escape)
{
   std::string name;

   for (const auto& [known, control] : text_format::control_codes())
   {
      if (control.code == escape[1])
      {
         name = known;
      }
   }

   if (name == "fill")
   {
      box.clear();
   }
   else if (name == "scroll")
   {
      box.keep();
      box.next_line();
   }
   else if (name == "wait_button")
   {
      box.keep();
   }
   else
   {
      box.add(escape, std::ranges::find(kKeptControls, name) != kKeptControls.end());
   }
}

} // namespace

std::vector<CodePage::Codes> of(const CodePage::Codes& codes, int lines, const text_picture::StandIns& stand_ins)
{
   Box box(static_cast<size_t>(std::max(1, lines)));

   for (size_t i = 0; i < codes.size() && codes[i] != text_format::kEnd; i += text_format::length_at(codes, i))
   {
      bool has_more = i + 1 < codes.size();

      if (codes[i] == text_format::kNewline)
      {
         box.next_line();
      }
      else if (codes[i] == text_format::kPageBreak)
      {
         box.keep();
         box.clear();
      }
      else if (codes[i] == text_format::kPrompt)
      {
         box.keep();
      }
      else if (codes[i] == text_format::kPlaceholder && has_more)
      {
         auto shown = stand_ins.find(codes[i + 1]);
         box.add(shown != stand_ins.end() ? shown->second : CodePage::Codes(), false);
      }
      else if (codes[i] == text_format::kControl && has_more)
      {
         size_t end = std::min(codes.size(), i + text_format::length_at(codes, i));
         apply_control(box, {codes.begin() + static_cast<ptrdiff_t>(i), codes.begin() + static_cast<ptrdiff_t>(end)});
      }
      else
      {
         box.add({codes[i]}, false);
      }
   }

   box.keep();
   return std::move(box.screens);
}

PixelImage draw(const CompiledFont& font, const CodePage::Codes& screen, int width, int lines)
{
   constexpr TextPens kPens = TextPens::preview();
   PixelImage text = text_picture::render(font, screen, kPens, kMargin);
   PixelImage picture = PixelImage::blank(std::max(width, 1) + kMargin + kMargin,
                                          lines * font.line_height + kMargin + kMargin);

   for (int y = 0; y < picture.h; y++)
   {
      for (int x = 0; x < picture.w; x++)
      {
         Rgb color = kPens.color(kPens.background);

         if (x < text.w && y < text.h)
         {
            size_t from = static_cast<size_t>(y * text.w + x) * PixelImage::kPixelBytes;
            color = {text.rgba[from], text.rgba[from + PixelImage::kGreen], text.rgba[from + PixelImage::kBlue]};
         }

         picture.set(static_cast<size_t>(y * picture.w + x), color);
      }
   }

   return picture;
}

} // namespace jasper::box_screens
