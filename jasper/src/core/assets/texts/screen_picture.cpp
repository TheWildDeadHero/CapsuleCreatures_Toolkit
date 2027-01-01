/// @file
/// See screen_picture.h.
#include "assets/texts/screen_picture.h"

#include <algorithm>
#include <array>
#include <optional>
#include <vector>

#include "assets/texts/page_text.h"
#include "compilers/colors.h"
#include "text.h"

namespace jasper::screen_picture
{

namespace
{

constexpr int kCell = static_cast<int>(FontSheet::kCell);

/// Cells a line of a layer holds.
constexpr int kLayerColumns = 32;

/// @name Where the credits stand
///@{
constexpr int kCreditsColumn = 15;
constexpr int kHeadingRow = 14;
constexpr int kNamesRow = 16;
///@}

/// The text box, in cells.
constexpr int kBoxLeft = 0;
constexpr int kBoxTop = 14;
constexpr int kBoxWidth = 30;
constexpr int kBoxHeight = 6;

/// Cells between the box's left edge and its text.
constexpr int kTextInset = 2;

/// What is shown for a character the page lacks.
constexpr const char* kFallback = "?";

/// @name Colors
///@{
constexpr Color5 kBlack = {0, 0, 0};
constexpr Color5 kInk = {31, 31, 31};
constexpr Color5 kHeadingInk = {31, 28, 8};
constexpr Color5 kShadow = {2, 3, 8};
constexpr Color5 kBoxFill = {3, 5, 12};
constexpr Color5 kBoxFrame = {26, 28, 31};
///@}

/// A screen being drawn.
class Screen
{
public:
   explicit Screen(const PageFont& font) :
      image(PixelImage::blank(kWidth, kHeight)), font_(font)
   {
      fill(0, 0, kWidth, kHeight, kBlack);

      if (const CodePage::Codes* codes = font.page->codes_of(kFallback))
      {
         fallback_ = codes->front();
      }
   }

   /// Draws a text.
   /// @param is_opaque  whether the cells hide what is behind them
   /// @param end        the first column that is not drawn
   void draw(int column, int row, const std::string& text, Align align, Color5 ink, bool is_opaque = false,
             int end = kLayerColumns)
   {
      constexpr int kHalf = 2;

      for (const std::string& line : split(text, '\n'))
      {
         std::vector<std::optional<int>> cells = page_text::cells(*font_.page, line);
         auto width = static_cast<int>(cells.size());
         int start = align == Align::Center ? column - width / kHalf : align == Align::Right ? column - width + 1
                                                                                             : column;
         start = std::max(0, start);

         for (int i = 0; i < width && start + i < end; i++)
         {
            std::optional<int> code = cells[static_cast<size_t>(i)];
            draw_cell(start + i, row, code ? code : fallback_, ink, is_opaque);
         }

         row++;
      }
   }

   /// Fills an area, in pixels.
   void fill(int left, int top, int w, int h, Color5 color)
   {
      for (int y = top; y < top + h; y++)
      {
         for (int x = left; x < left + w; x++)
         {
            put(x, y, color);
         }
      }
   }

   PixelImage image;

private:
   void draw_cell(int column, int row, std::optional<int> code, Color5 ink, bool is_opaque)
   {
      auto glyph = code ? font_.glyphs.find(*code) : font_.glyphs.end();

      if (glyph == font_.glyphs.end())
      {
         return;
      }

      for (int y = 0; y < kCell; y++)
      {
         for (int x = 0; x < kCell; x++)
         {
            FontSheet::Pixel pixel = glyph->second[static_cast<size_t>(y)][static_cast<size_t>(x)];

            if (pixel != FontSheet::Pixel::Empty || is_opaque)
            {
               put(column * kCell + x, row * kCell + y, pixel == FontSheet::Pixel::Ink ? ink
                      : pixel == FontSheet::Pixel::Shadow ? kShadow : kBoxFill);
            }
         }
      }
   }

   void put(int x, int y, Color5 color)
   {
      if (x >= 0 && x < kWidth && y >= 0 && y < kHeight)
      {
         image.set(static_cast<size_t>(y * kWidth + x), color.expanded());
      }
   }

   const PageFont& font_;
   std::optional<int> fallback_;
};

} // namespace

PixelImage credits_page(const PageFont& font, const std::string& heading, const std::string& names)
{
   Screen screen(font);
   screen.draw(kCreditsColumn, kHeadingRow, heading, Align::Center, kHeadingInk);
   screen.draw(kCreditsColumn, kNamesRow, names, Align::Center, kInk);
   return std::move(screen.image);
}

PixelImage text_box(const PageFont& font, const std::string& text)
{
   Screen screen(font);
   screen.fill(kBoxLeft * kCell, kBoxTop * kCell, kBoxWidth * kCell, kBoxHeight * kCell, kBoxFrame);
   screen.fill(kBoxLeft * kCell + 1, kBoxTop * kCell + 1, kBoxWidth * kCell - 1 - 1, kBoxHeight * kCell - 1 - 1,
               kBoxFill);
   screen.draw(kBoxLeft + kTextInset, kBoxTop + 1, text, Align::Left, kInk, true, kBoxLeft + kBoxWidth - 1);
   return std::move(screen.image);
}

PixelImage text_layer(const PageFont& font, const std::string& text, int column, int row, Align align)
{
   Screen screen(font);
   screen.draw(column, row, text, align, kInk);
   return std::move(screen.image);
}

} // namespace jasper::screen_picture
