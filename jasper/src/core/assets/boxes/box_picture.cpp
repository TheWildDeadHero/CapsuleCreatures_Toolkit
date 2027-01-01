/// @file
/// See box_picture.h.
#include "assets/boxes/box_picture.h"

#include <algorithm>

#include "assets/boxes/box_style.h"
#include "compilers/assets/text_box_compiler.h"
#include "compilers/png_file.h"
#include "errors.h"

namespace jasper::box_picture
{

namespace
{

constexpr int kTile = box_limits::kTile;
constexpr int kColumns = box_limits::kFrameColumns;
constexpr int kFirst = 0;
constexpr int kMiddle = 1;
constexpr int kLast = kColumns - 1;

int part_of(int at, int first, int last)
{
   return at == first ? kFirst : at == last ? kLast : kMiddle;
}

/// Pixels from the outer edge of a part, or a whole tile for the middle one.
int from_edge(int at, int part)
{
   return part == kFirst ? at : part == kLast ? kTile - 1 - at : kTile;
}

void fill(PixelImage& image, int left, int top, int w, int h, Rgb color)
{
   for (int y = top; y < top + h; y++)
   {
      for (int x = left; x < left + w; x++)
      {
         put(image, x, y, color);
      }
   }
}

/// The frame's picture, or nothing when there is none or it does not fit.
std::optional<IndexedImage> picture_of(const json::Object& style, const std::filesystem::path& folder)
{
   std::string file = box_style::frame_image(style);

   if (file.empty())
   {
      file = box_style::preview_image(style);
   }

   if (file.empty())
   {
      return std::nullopt;
   }

   try
   {
      IndexedImage image = png::read_indices(folder / file);
      bool fits = image.w == text_boxes::kFramePixels && image.h == text_boxes::kFramePixels;
      return fits ? std::optional(std::move(image)) : std::nullopt;
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

void draw_frame(PixelImage& image, const json::Object& style, const std::filesystem::path& folder)
{
   TextPens pens = box_style::frame_pens(style);
   std::array<TilePixels, box_limits::kFrameParts> parts = frame_parts(style, folder);

   for (const FrameCell& cell : frame_cells(style))
   {
      const TilePixels& pixels = parts[static_cast<size_t>(cell.part)];

      for (int i = 0; i < Tile::kPixels; i++)
      {
         // Entry 0 is clear.
         if (int entry = pixels[static_cast<size_t>(i)]; entry != 0)
         {
            put(image, cell.x * kTile + i % kTile, cell.y * kTile + i / kTile, pens.color(entry));
         }
      }
   }
}

} // namespace

std::vector<FrameCell> frame_cells(const json::Object& style)
{
   int left = box_style::window(style, "x");
   int top = box_style::window(style, "y");
   int right = left + box_style::window(style, "width");
   int bottom = top + box_style::window(style, "height");
   int first_x = left - box_style::frame(style, "pad_left") - 1;
   int first_y = top - box_style::frame(style, "pad_top") - 1;
   int last_x = right + box_style::frame(style, "pad_right");
   int last_y = bottom + box_style::frame(style, "pad_bottom");
   std::vector<FrameCell> cells;

   for (int y = std::max(0, first_y); y <= last_y; y++)
   {
      for (int x = std::max(0, first_x); x <= last_x; x++)
      {
         if (x < left || x >= right || y < top || y >= bottom)
         {
            cells.push_back({x, y, part_of(y, first_y, last_y) * kColumns + part_of(x, first_x, last_x)});
         }
      }
   }

   return cells;
}

std::array<TilePixels, box_limits::kFrameParts> frame_parts(const json::Object& style,
                                                            const std::filesystem::path& folder)
{
   std::optional<IndexedImage> image = picture_of(style, folder);
   auto [outer, inner] = box_style::frame_entries(style);
   int paper = box_style::window(style, "background");
   std::array<TilePixels, box_limits::kFrameParts> parts{};

   for (int part = 0; part < box_limits::kFrameParts; part++)
   {
      int column = part % kColumns;
      int row = part / kColumns;

      for (int i = 0; i < Tile::kPixels; i++)
      {
         int x = i % kTile;
         int y = i / kTile;
         int depth = std::min(from_edge(x, column), from_edge(y, row));
         int entry = image ? image->indices[static_cast<size_t>((row * kTile + y) * image->w + column * kTile + x)]
                     : depth == 0 ? outer : depth == 1 ? inner : paper;
         parts[static_cast<size_t>(part)][static_cast<size_t>(i)] = static_cast<uint8_t>(entry);
      }
   }

   return parts;
}

PixelImage draw(const json::Object& style, const std::filesystem::path& folder,
                const std::optional<WindowPixels>& shown)
{
   TextPens pens = box_style::pens(style);
   PixelImage image = PixelImage::blank(box_limits::kScreenColumns * kTile, box_limits::kScreenRows * kTile);
   fill(image, 0, 0, image.w, image.h, pens.color(0));

   if (!style.get(box_settings::kFrame).is_null())
   {
      draw_frame(image, style, folder);
   }

   int left = box_style::window(style, "x") * kTile;
   int top = box_style::window(style, "y") * kTile;
   int across = box_style::window(style, "width") * kTile;
   int down = box_style::window(style, "height") * kTile;
   fill(image, left, top, across, down, pens.color(pens.background));

   if (!shown)
   {
      return image;
   }

   for (int y = 0; y < std::min(shown->h, down); y++)
   {
      for (int x = 0; x < std::min(shown->w, across); x++)
      {
         put(image, left + x, top + y, pens.color(shown->entries[static_cast<size_t>(y * shown->w + x)]));
      }
   }

   return image;
}

std::optional<PixelImage> arrow_strip(const json::Object& style, const std::filesystem::path& folder)
{
   constexpr int kGap = 2;
   constexpr int kPixelBits = 4;
   constexpr uint32_t kPixelMask = 0xF;
   constexpr int kWidth = text_boxes::kArrowWidth;
   std::optional<CompiledArrow> arrow = box_style::compiled_arrow(style, folder);

   if (!arrow)
   {
      return std::nullopt;
   }

   TextPens pens = box_style::pens(style);
   auto steps = static_cast<int>(arrow->steps.size());
   PixelImage image = PixelImage::blank(steps * (kWidth + kGap) - kGap, arrow->height);
   fill(image, 0, 0, image.w, image.h, pens.color(0));

   for (int step = 0; step < steps; step++)
   {
      int left = step * (kWidth + kGap);
      auto first = static_cast<size_t>(arrow->steps[static_cast<size_t>(step)]);
      fill(image, left, 0, kWidth, arrow->height, pens.color(pens.background));

      for (int y = 0; y < arrow->height && first + static_cast<size_t>(y) < arrow->rows.size(); y++)
      {
         for (int x = 0; x < kWidth; x++)
         {
            uint32_t entry = arrow->rows[first + static_cast<size_t>(y)] >> (x * kPixelBits) & kPixelMask;

            if (entry != 0)
            {
               put(image, left + x, y, pens.color(static_cast<int>(entry)));
            }
         }
      }
   }

   return image;
}

void put(PixelImage& image, int x, int y, Rgb color)
{
   if (x >= 0 && x < image.w && y >= 0 && y < image.h)
   {
      image.set(static_cast<size_t>(y * image.w + x), color);
   }
}

} // namespace jasper::box_picture
