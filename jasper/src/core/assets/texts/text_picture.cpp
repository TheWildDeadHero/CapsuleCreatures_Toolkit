/// @file
/// See text_picture.h.
#include "assets/texts/text_picture.h"

#include <algorithm>
#include <functional>
#include <optional>

#include "game_text/text_format.h"
#include "text.h"
#include "unicode.h"

namespace jasper::text_picture
{

namespace
{

/// @name How a compiled font packs its pixels
///@{
constexpr int kPixelsPerByte = 4;
constexpr int kBitsPerPixel = 2;
constexpr int kPixelMask = 3;
///@}

/// What a text does to the picture.
struct Item
{
   enum class Kind
   {
      Glyph,
      Ink,
      Shadow,
      Background,
      MinSpacing,
      MoveX,
      MoveY,
      Clear,
      ClearTo,
   };

   Kind kind;
   int value;

   /// Whether it still holds on the next line.
   bool stays() const
   {
      return kind == Kind::Ink || kind == Kind::Shadow || kind == Kind::Background || kind == Kind::MinSpacing;
   }
};

using Line = std::vector<Item>;

/// What a control with one number does, or nothing when it does not show.
std::optional<Item::Kind> kind_of(const std::string& control)
{
   static const std::map<std::string, Item::Kind> kKinds = {
      {"color", Item::Kind::Ink}, {"highlight", Item::Kind::Background}, {"shadow", Item::Kind::Shadow},
      {"shift_right", Item::Kind::MoveX}, {"skip_to", Item::Kind::MoveX}, {"shift_down", Item::Kind::MoveY},
      {"clear", Item::Kind::Clear}, {"clear_to", Item::Kind::ClearTo}, {"min_spacing", Item::Kind::MinSpacing},
   };
   auto found = kKinds.find(control);
   return found != kKinds.end() ? std::optional(found->second) : std::nullopt;
}

void apply_control(const std::string& name, const CodePage::Codes& given, std::vector<Line>& lines)
{
   if (name == "fill")
   {
      // The window is cleared and the pen starts over; the colors still hold.
      Line kept;

      for (const Line& line : lines)
      {
         std::ranges::copy_if(line, std::back_inserter(kept), &Item::stays);
      }

      lines = {kept};
      return;
   }

   if (name == "scroll")
   {
      lines.emplace_back();
      return;
   }

   if (name == "colors")
   {
      constexpr std::array kPens = {Item::Kind::Ink, Item::Kind::Background, Item::Kind::Shadow};

      for (size_t i = 0; given.size() == kPens.size() && i < kPens.size(); i++)
      {
         lines.back().push_back({kPens[i], given[i]});
      }

      return;
   }

   if (std::optional<Item::Kind> kind = kind_of(name); kind && !given.empty())
   {
      lines.back().push_back({*kind, given.front()});
   }
}

/// The lines on show at the end of a text.
std::vector<Line> lines_of(const CodePage::Codes& codes, const StandIns& stand_ins)
{
   std::vector<Line> lines(1);

   for (size_t i = 0; i < codes.size() && codes[i] != text_format::kEnd; i += text_format::length_at(codes, i))
   {
      switch (codes[i])
      {
      case text_format::kNewline:
      case text_format::kPageBreak:
      case text_format::kPrompt:
         lines.emplace_back();
         break;

      case text_format::kPlaceholder:
         if (i + 1 < codes.size())
         {
            if (auto shown = stand_ins.find(codes[i + 1]); shown != stand_ins.end())
            {
               std::ranges::transform(shown->second, std::back_inserter(lines.back()),
                                      [](int code) { return Item{Item::Kind::Glyph, code}; });
            }

            break;
         }

         lines.back().push_back({Item::Kind::Glyph, codes[i]});
         break;

      case text_format::kControl:
      {
         size_t end = std::min(codes.size(), i + text_format::length_at(codes, i));
         size_t first = std::min(end, i + text_format::kEscapeHead);
         CodePage::Codes given(codes.begin() + static_cast<ptrdiff_t>(first),
                               codes.begin() + static_cast<ptrdiff_t>(end));
         apply_control(i + 1 < codes.size() ? text_format::control_name(codes[i + 1]) : "", given, lines);
         break;
      }

      default:
         lines.back().push_back({Item::Kind::Glyph, codes[i]});
         break;
      }
   }

   return lines;
}

/// What a pen that moves over lines, the way the engine's window moves it, meets.
struct PenEvents
{
   std::function<void(int code, int x, int y)> glyph;
   std::function<void(int x, int y, int width)> clear;
   std::function<void(Item pen)> set_pen = [](Item) {};
};

void walk(const CompiledFont& font, const std::vector<Line>& lines, const PenEvents& on)
{
   int x = 0;
   int y = 0;
   int min_spacing = 0;

   for (size_t n = 0; n < lines.size(); n++)
   {
      if (n > 0)
      {
         x = 0;
         y += font.line_height;
      }

      for (Item item : lines[n])
      {
         switch (item.kind)
         {
         case Item::Kind::Glyph:
         {
            on.glyph(item.value, x, y);
            x += pen_after(font, item.value, min_spacing);
            int gap = min_spacing - glyph_width(font, item.value);

            if (min_spacing > 0 && gap > 0)
            {
               on.clear(x - gap, y, gap);
            }

            break;
         }

         case Item::Kind::MoveX:
            x = item.value;
            break;

         case Item::Kind::MoveY:
            y = item.value;
            break;

         case Item::Kind::Clear:
            if (item.value > 0)
            {
               on.clear(x, y, item.value);
               x += item.value;
            }

            break;

         case Item::Kind::ClearTo:
            if (item.value > x)
            {
               on.clear(x, y, item.value - x);
               x = item.value;
            }

            break;

         case Item::Kind::MinSpacing:
            min_spacing = item.value;
            break;

         default:
            on.set_pen(item);
            break;
         }
      }
   }
}

/// Pixels a text takes.
struct Size
{
   int w = 1;
   int h = 0;
};

Size measure(const CompiledFont& font, const std::vector<Line>& lines)
{
   Size size = {1, static_cast<int>(lines.size()) * font.line_height};

   auto widen = [&](int right) { size.w = std::max(size.w, right); };

   for (const Line& line : lines)
   {
      walk(font, {line}, {[&](int code, int x, int) { widen(x + advance(font, code)); },
                          [&](int x, int, int width) { widen(x + width); }});
   }

   walk(font, lines, {[&](int, int, int y) { size.h = std::max(size.h, y + font.line_height); },
                      [](int, int, int) {}});
   return size;
}

} // namespace

int glyph_width(const CompiledFont& font, int code)
{
   int place = code - font.first;
   return place >= 0 && place < static_cast<int>(font.widths.size()) ? font.widths[static_cast<size_t>(place)] : 0;
}

int advance(const CompiledFont& font, int code)
{
   int place = code - font.first;
   return place >= 0 && place < static_cast<int>(font.widths.size()) ? font.advance(code) : 0;
}

int glyph_rows(const CompiledFont& font)
{
   return font.glyph_height > 0 && font.glyph_height < font.cell_h ? font.glyph_height : font.cell_h;
}

int pen_after(const CompiledFont& font, int code, int min_spacing)
{
   return min_spacing == 0 ? advance(font, code) : std::max(glyph_width(font, code), min_spacing);
}

GlyphRows drawn_pixels(const CompiledFont& font, int code)
{
   int place = code - font.first;

   if (place < 0 || place >= static_cast<int>(font.glyphs.size()))
   {
      return {};
   }

   const std::vector<uint8_t>& packed = font.glyphs[static_cast<size_t>(place)];
   int row_bytes = font.cell_w / kPixelsPerByte;
   auto columns = static_cast<size_t>(std::min(glyph_width(font, code), font.cell_w));
   GlyphRows rows(static_cast<size_t>(glyph_rows(font)), std::vector<int>(columns));

   for (size_t y = 0; y < rows.size(); y++)
   {
      for (size_t x = 0; x < columns; x++)
      {
         size_t byte = y * static_cast<size_t>(row_bytes) + x / kPixelsPerByte;
         int shift = static_cast<int>(x % kPixelsPerByte) * kBitsPerPixel;
         rows[y][x] = packed[byte] >> shift & kPixelMask;
      }
   }

   return rows;
}

int glyph_entry(int pixel, int ink, int shadow, int background)
{
   return pixel == kInk ? ink : pixel == kShadow ? shadow : background;
}

CodePage::Codes stand_in(const std::string& name, const CodePage& page)
{
   CodePage::Codes codes;

   for (uint32_t point : code_points(capitals(split_once(name, ':').first)))
   {
      if (const CodePage::Codes* known = page.codes_of(text_of({point})))
      {
         codes.insert(codes.end(), known->begin(), known->end());
      }
   }

   return codes;
}

PixelImage render(const CompiledFont& font, const CodePage::Codes& codes, const TextPens& pens, int margin,
                  const StandIns& stand_ins)
{
   std::vector<Line> lines = lines_of(codes, stand_ins);
   Size size = measure(font, lines);
   PixelImage picture = PixelImage::blank(size.w + margin + margin, size.h + margin + margin);
   TextPens now = pens;

   for (size_t i = 0; i < picture.count(); i++)
   {
      picture.set(i, pens.color(pens.background));
   }

   auto put = [&](int x, int y, int entry)
   {
      x += margin;
      y += margin;

      if (entry != 0 && x >= 0 && x < picture.w && y >= 0 && y < picture.h)
      {
         picture.set(static_cast<size_t>(y) * static_cast<size_t>(picture.w) + static_cast<size_t>(x),
                     now.color(entry));
      }
   };

   PenEvents drawing;
   drawing.glyph = [&](int code, int x, int y)
   {
      GlyphRows rows = drawn_pixels(font, code);

      for (int row = 0; const std::vector<int>& pixels : rows)
      {
         for (int column = 0; int pixel : pixels)
         {
            put(x + column++, y + row, glyph_entry(pixel, now.ink, now.shadow, now.background));
         }

         row++;
      }
   };
   drawing.clear = [&](int x, int y, int width)
   {
      for (int row = 0; row < glyph_rows(font); row++)
      {
         for (int column = 0; column < width; column++)
         {
            put(x + column, y + row, now.background);
         }
      }
   };
   drawing.set_pen = [&](Item pen)
   {
      int& entry = pen.kind == Item::Kind::Ink ? now.ink : pen.kind == Item::Kind::Shadow ? now.shadow
                                                                                          : now.background;
      entry = pen.value;
   };
   walk(font, lines, drawing);
   return picture;
}

} // namespace jasper::text_picture
