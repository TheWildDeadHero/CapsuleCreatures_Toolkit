/// @file
/// See plan_picture.h.
#include "assets/screens/plans/plan_picture.h"

#include <algorithm>
#include <array>
#include <climits>
#include <span>
#include <tuple>
#include <vector>

#include "assets/screens/plans/plan_limits.h"
#include "assets/screens/plans/plan_memory.h"
#include "assets/screens/screen_tiles.h"
#include "assets/texts/screen_picture.h"
#include "compilers/assets/screen_asset_compiler.h"

namespace jasper::plan_picture
{

namespace
{

constexpr int kWidth = screen_picture::kWidth;
constexpr int kHeight = screen_picture::kHeight;
constexpr int kHalf = 2;
constexpr int16_t kNothing = -1;
constexpr Rgb kGuideColor = {255, 224, 0};

/// The colors of a layer of the screen, by their place in the palette.
using Pixels = std::vector<int16_t>;

/// The colors of 16 banks as the screen shows them.
using Shown = std::array<Rgb, std::tuple_size_v<PlanMemory::Colors>>;

/// The colors of 16 banks with a fade's part of its color.
Shown faded(const PlanMemory::Colors& colors, const std::optional<FadeState>& fade, bool is_sprites)
{
   Shown shown;

   for (size_t i = 0; i < colors.size(); i++)
   {
      size_t bank = i / screen_colors::kBankSize + (is_sprites ? MapEntry::kBanks : 0);
      int color = colors.at(i);

      if (fade && (fade->mask >> bank & 1) != 0)
      {
         color = PlanFade::blend(color, fade->color, is_sprites ? fade->sprites : fade->background, fade->rounding);
      }

      shown.at(i) = Color5::from_bgr555(color).expanded();
   }

   return shown;
}

Pixels empty_pixels()
{
   return Pixels(static_cast<size_t>(kWidth * kHeight), kNothing);
}

void put_tile(Pixels& pixels, int x, int y, const Tile& tile, int bank, MapEntry flips)
{
   int flip_bits = (flips.is_flipped_h ? Tile::kFlipH : 0) | (flips.is_flipped_v ? Tile::kFlipV : 0);

   for (int i = 0; i < Tile::kPixels; i++)
   {
      int color = tile.pixel(i % Tile::kSize, i / Tile::kSize, flip_bits);
      int px = x + i % Tile::kSize;
      int py = y + i / Tile::kSize;

      if (color != 0 && px >= 0 && px < kWidth && py >= 0 && py < kHeight)
      {
         pixels[static_cast<size_t>(py * kWidth + px)] = static_cast<int16_t>(bank * screen_colors::kBankSize + color);
      }
   }
}

MapEntry entry_at(const PlanMemory::Bytes& memory, const PlanLayer& layer, int cell)
{
   auto byte_at = [&](int64_t at)
   {
      bool is_inside = at >= 0 && at < static_cast<int64_t>(memory.size());
      return is_inside ? memory[static_cast<size_t>(at)] : 0;
   };
   int64_t map = static_cast<int64_t>(layer.screen_block) * plan_limits::kScreenBlockBytes;

   if (layer.is_affine)
   {
      return MapEntry{byte_at(map + cell)};
   }

   int64_t at = map + static_cast<int64_t>(cell) * plan_limits::kEntryBytes;
   return MapEntry::of(byte_at(at) | byte_at(at + 1) << CHAR_BIT);
}

/// A layer's colors, by their place in the palette.
Pixels draw_layer(const PlanMemory::Bytes& memory, const PlanLayer& layer)
{
   Pixels pixels = empty_pixels();
   int scroll_x = layer.is_affine ? 0 : layer.scroll_x;
   int scroll_y = layer.is_affine ? 0 : layer.scroll_y;
   int offset_x = PlanLayer::wrapped(scroll_x, Tile::kSize);
   int offset_y = PlanLayer::wrapped(scroll_y, Tile::kSize);
   int first_x = (scroll_x - offset_x) / Tile::kSize;
   int first_y = (scroll_y - offset_y) / Tile::kSize;
   PlanSize cells = layer.cells();

   for (int y = 0; y <= kHeight / Tile::kSize; y++)
   {
      for (int x = 0; x <= kWidth / Tile::kSize; x++)
      {
         // A layer that turns ends at its edges; the others repeat.
         if (layer.is_affine && (x >= cells.w || y >= cells.h))
         {
            continue;
         }

         MapEntry entry = entry_at(memory, layer, layer.cell_at(first_x + x, first_y + y));
         int64_t start = static_cast<int64_t>(layer.char_block) * plan_limits::kCharBlockBytes +
                         static_cast<int64_t>(entry.tile) * layer.tile_bytes();

         if (start >= 0 && start + layer.tile_bytes() <= static_cast<int64_t>(memory.size()))
         {
            auto bytes = std::span(memory).subspan(static_cast<size_t>(start), static_cast<size_t>(layer.tile_bytes()));
            put_tile(pixels, x * Tile::kSize - offset_x, y * Tile::kSize - offset_y,
                     screen_tiles::decode(bytes, layer.bpp()), layer.is_8bpp() ? 0 : entry.bank, entry);
         }
      }
   }

   return pixels;
}

/// The screen line a sprite's box starts at: among equals the lower one is in front.
int line_of(const PlanSprite& sprite)
{
   constexpr int kOamLines = 256;
   int line = PlanLayer::wrapped(sprite.y - sprite.box.h / kHalf, kOamLines);
   return line >= kHeight ? line - kOamLines : line;
}

void draw_sprite(Pixels& pixels, const PlanSprite& sprite, const PlanMemory::Bytes& tiles, int first_tile, int bank)
{
   constexpr size_t kTileBytes = screen_assets::kTileBytes4bpp;
   int across = sprite.pixels.w / Tile::kSize;
   int down = sprite.pixels.h / Tile::kSize;

   for (int i = 0; i < across * down; i++)
   {
      int number = first_tile + sprite.frame + i;

      if (number < 0 || number >= plan_limits::kSpriteTiles)
      {
         continue;
      }

      int row = sprite.flips.is_flipped_v ? down - 1 - i / across : i / across;
      int column = sprite.flips.is_flipped_h ? across - 1 - i % across : i % across;
      auto bytes = std::span(tiles).subspan(static_cast<size_t>(number) * kTileBytes, kTileBytes);
      put_tile(pixels, sprite.x - sprite.pixels.w / kHalf + column * Tile::kSize,
               sprite.y - sprite.pixels.h / kHalf + row * Tile::kSize, screen_tiles::decode(bytes, screen_tiles::kBpp4),
               bank, sprite.flips);
   }
}

using Priorities = std::array<Pixels, plan_limits::kPriorities>;

/// The sprites' colors for each priority.
Priorities draw_sprites(const ScreenPlan& plan, const PlanMemory& memory)
{
   Priorities layers;
   layers.fill(empty_pixels());
   std::vector<SheetPlace> places = memory.sheets();
   PlanMemory::Bytes tiles = memory.sprite_tiles(places);
   PlanMemory::Banks banks = memory.sprite_banks();
   std::vector<PlanSprite> sprites = plan.sprites();
   std::ranges::stable_sort(sprites, {}, [](const PlanSprite& sprite)
                            { return std::tuple(sprite.priority, sprite.subpriority, -line_of(sprite)); });

   // The one in front is drawn last.
   std::ranges::reverse(sprites);

   for (const PlanSprite& sprite : sprites)
   {
      auto place = std::ranges::find_if(places, [&](const SheetPlace& known)
                                        { return known.start >= 0 && known.tag == sprite.sheet; });

      if (!sprite.is_window && place != places.end())
      {
         int priority = std::clamp(sprite.priority, 0, plan_limits::kPriorities - 1);
         draw_sprite(layers.at(static_cast<size_t>(priority)), sprite, tiles, place->start,
                     PlanMemory::bank_of(banks, sprite.palette_tag).value_or(0));
      }
   }

   return layers;
}

PixelImage compose(const ScreenPlan& plan, const PlanMemory& memory, const std::optional<FadeState>& fade)
{
   PlanMemory::Bytes tiles = memory.backgrounds();
   const std::vector<int>& existing = ScreenPlan::layers_of(plan.mode());
   std::vector<std::pair<int, Pixels>> layers;

   for (const auto& [bg, layer] : memory.layers())
   {
      if (layer.is_shown && std::ranges::count(existing, bg) != 0)
      {
         layers.emplace_back(layer.priority, draw_layer(tiles, layer));
      }
   }

   Priorities sprites = draw_sprites(plan, memory);
   auto [backgrounds, objects] = memory.palettes();
   Shown background_colors = faded(backgrounds, fade, false);
   Shown sprite_colors = faded(objects, fade, true);
   PixelImage image = PixelImage::blank(kWidth, kHeight);

   for (size_t i = 0; i < image.count(); i++)
   {
      Rgb color = background_colors.front();

      for (int priority = 0; priority < plan_limits::kPriorities; priority++)
      {
         if (int16_t sprite = sprites.at(static_cast<size_t>(priority))[i]; sprite >= 0)
         {
            color = sprite_colors.at(static_cast<size_t>(sprite));
            break;
         }

         auto hit = std::ranges::find_if(layers, [&](const auto& layer)
                                         { return layer.first == priority && layer.second[i] >= 0; });

         if (hit != layers.end())
         {
            color = background_colors.at(static_cast<size_t>(hit->second[i]));
            break;
         }
      }

      image.set(i, color);
   }

   return image;
}

void put(PixelImage& image, int x, int y)
{
   if (x >= 0 && x < image.w && y >= 0 && y < image.h)
   {
      image.set(static_cast<size_t>(y * image.w + x), kGuideColor);
   }
}

void outline(PixelImage& image, int x, int y, int w, int h)
{
   for (int i = 0; i < w; i++)
   {
      put(image, x + i, y);
      put(image, x + i, y + h - 1);
   }

   for (int i = 0; i < h; i++)
   {
      put(image, x, y + i);
      put(image, x + w - 1, y + i);
   }
}

void draw_guides(PixelImage& image, const ScreenPlan& plan, const PlanMemory& memory)
{
   for (const PlanWindow& window : plan.windows())
   {
      auto layer = memory.layers().find(window.bg);
      bool is_there = layer != memory.layers().end();
      outline(image, window.x * Tile::kSize - (is_there ? layer->second.scroll_x : 0),
              window.y * Tile::kSize - (is_there ? layer->second.scroll_y : 0), window.w * Tile::kSize,
              window.h * Tile::kSize);
   }

   for (const PlanSprite& sprite : plan.sprites())
   {
      outline(image, sprite.x - sprite.box.w / kHalf, sprite.y - sprite.box.h / kHalf, sprite.box.w, sprite.box.h);
   }
}

} // namespace

PixelImage draw(const ScreenPlan& plan, PlanAssets& assets, const View& view)
{
   PlanMemory memory(plan, assets, view.is_later);
   PixelImage image = compose(plan, memory, view.fade);

   if (view.has_guides)
   {
      draw_guides(image, plan, memory);
   }

   return image;
}

} // namespace jasper::plan_picture
