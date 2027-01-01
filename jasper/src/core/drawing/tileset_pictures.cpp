/// @file
/// See tileset_pictures.h.
#include "drawing/tileset_pictures.h"

#include <algorithm>

#include "drawing/map_picture.h"

namespace jasper
{

namespace
{

using tileset_edits::kSide;

/// Brightness between the grays that stand for the colors of a bank the tileset has none for.
constexpr int kGrayStep = 2;

/// How the targets of an animation are laid out, and what is behind them.
constexpr int kTargetGap = 4;
constexpr int kTargetsPerRow = 8;
constexpr Rgb kTargetBackground = {40, 40, 48};

/// Bytes the engine keeps for a tile, for an animation, and for a target besides its first.
constexpr int kTileBytes = 32;
constexpr int kAnimationBytes = 12;
constexpr int kTargetBytes = 4;

void draw(PixelImage& image, const Tile& tile, const Bank& colors, int left, int top, int flips)
{
   for (int y = 0; y < Tile::kSize; y++)
   {
      for (int x = 0; x < Tile::kSize; x++)
      {
         if (int index = tile.pixel(x, y, flips); index != 0)
         {
            image.set(static_cast<size_t>((top + y) * image.w + left + x),
                      colors[static_cast<size_t>(index - 1)].expanded());
         }
      }
   }
}

void fill(PixelImage& image, const CellArea& area, Rgb color)
{
   for (int y = area.y; y < area.y + area.h; y++)
   {
      for (int x = area.x; x < area.x + area.w; x++)
      {
         image.set(static_cast<size_t>(y * image.w + x), color);
      }
   }
}

/// How many rows hold a number of things.
int rows_for(int count, int per_row)
{
   return (count + per_row - 1) / per_row;
}

} // namespace

TilesetPictures::TilesetPictures(std::shared_ptr<const Tileset> tileset, std::shared_ptr<const CompiledMap> preview,
                                 int bank) :
   tileset_(std::move(tileset)), preview_(std::move(preview)), bank_(bank)
{
}

const Tileset& TilesetPictures::tileset() const
{
   return *tileset_;
}

Bank TilesetPictures::colors_of(const Sheet& sheet, int bank) const
{
   if (auto own = tileset_->palettes.find(sheet.group); own != tileset_->palettes.end())
   {
      return own->second;
   }

   int at = bank - (tileset_->place ? tileset_->place->palette : 0);

   if (at >= 0 && at < static_cast<int>(tileset_->bank_colors.size()))
   {
      return tileset_->bank_colors[static_cast<size_t>(at)];
   }

   Bank grays;

   for (int i = 0; i < kPaletteColors; i++)
   {
      int gray = (i + 1) * kGrayStep;
      grays[static_cast<size_t>(i)] = {gray, gray, gray};
   }

   return grays;
}

std::shared_ptr<const PixelImage> TilesetPictures::sheet(const std::string& name) const
{
   const Sheet* sheet = tileset_->sheets.find(name);

   if (sheet == nullptr)
   {
      return nullptr;
   }

   auto image = std::make_shared<PixelImage>(PixelImage::blank(sheet->image.w, sheet->image.h));
   Bank colors = colors_of(*sheet, bank_);

   for (size_t pixel = 0; pixel < sheet->image.indices.size(); pixel++)
   {
      if (int index = sheet->image.indices[pixel]; index != 0)
      {
         image->set(pixel, colors[static_cast<size_t>(index - 1)].expanded());
      }
   }

   return image;
}

PixelImage TilesetPictures::block(const tileset_edits::TileRows& rows) const
{
   int columns = rows.empty() ? 0 : static_cast<int>(rows.front().size());
   PixelImage image = PixelImage::blank(columns * Tile::kSize, static_cast<int>(rows.size()) * Tile::kSize);

   for (size_t y = 0; y < rows.size(); y++)
   {
      for (size_t x = 0; x < rows[y].size(); x++)
      {
         const std::optional<TileRef>& ref = rows[y][x];
         const Sheet* sheet = ref ? tileset_->sheets.find(ref->sheet) : nullptr;

         if (sheet != nullptr && ref->index < sheet->tile_count())
         {
            draw(image, sheet->tile(ref->index, ref->sheet), colors_of(*sheet, bank_),
                 static_cast<int>(x) * Tile::kSize, static_cast<int>(y) * Tile::kSize, ref->flips);
         }
      }
   }

   return image;
}

PixelImage TilesetPictures::metatile(const json::Object& metatile) const
{
   if (const json::Array* entries = metatile.array("entries"))
   {
      PixelImage image = PixelImage::blank(map_picture::kMetatile, map_picture::kMetatile);
      std::array<int, kMetatileTiles> numbers{};

      for (size_t i = 0; i < numbers.size() && i < entries->size(); i++)
      {
         const int64_t* number = (*entries)[i].integer();
         numbers[i] = number != nullptr ? static_cast<int>(*number) : 0;
      }

      if (preview_ != nullptr)
      {
         map_picture::draw_metatile(image, 0, 0, {preview_->tiles, preview_->palettes}, numbers);
      }

      return image;
   }

   const json::Array* tiles = metatile.array("tiles");
   tileset_edits::TileRows rows(kSide, std::vector<std::optional<TileRef>>(kSide));

   for (size_t i = 0; tiles != nullptr && i < tiles->size() && i < static_cast<size_t>(kMetatileTiles); i++)
   {
      rows[i / kSide][i % kSide] = tileset_edits::parse((*tiles)[i]);
   }

   return block(rows);
}

std::vector<std::shared_ptr<const PixelImage>> TilesetPictures::metatiles() const
{
   std::vector<std::shared_ptr<const PixelImage>> images;

   for (size_t i = 0; preview_ != nullptr && i < preview_->metatiles.size(); i++)
   {
      auto image = std::make_shared<PixelImage>(PixelImage::blank(map_picture::kMetatile, map_picture::kMetatile));
      map_picture::draw_metatile(*image, 0, 0, {preview_->tiles, preview_->palettes}, preview_->metatiles[i]);
      images.push_back(std::move(image));
   }

   return images;
}

// -- animations -------------------------------------------------------------------------------------------------------

std::vector<int> TilesetPictures::frames_at(const TileAnimation& animation, int time)
{
   std::vector<int> frames;
   int start = animation.targets.empty() ? 0 : animation.targets.front().phase.value_or(0);

   for (const AnimationTarget& target : animation.targets)
   {
      int step = (time + target.phase.value_or(start)) / animation.period + target.offset;
      frames.push_back(step % static_cast<int>(animation.frames.size()));
   }

   return frames;
}

std::shared_ptr<const PixelImage> TilesetPictures::targets(const TileAnimation& animation,
                                                           const std::string& frame_sheet, std::optional<int> bank,
                                                           int time) const
{
   const Sheet* sheet = tileset_->sheets.find(frame_sheet);

   if (sheet == nullptr || animation.targets.empty())
   {
      return nullptr;
   }

   std::vector<int> shown = frames_at(animation, time);
   int count = static_cast<int>(shown.size());

   // Four tiles are shown as a metatile, others in a row.
   int tiles_across = animation.count == kMetatileTiles ? kSide : animation.count;
   int w = tiles_across * Tile::kSize;
   int h = rows_for(animation.count, tiles_across) * Tile::kSize;
   int across = std::min(kTargetsPerRow, count);
   Bank colors = colors_of(*sheet, bank.value_or(bank_));
   auto image = std::make_shared<PixelImage>(PixelImage::blank(
      across * (w + kTargetGap) + kTargetGap, rows_for(count, across) * (h + kTargetGap) + kTargetGap));

   for (int k = 0; k < count; k++)
   {
      int left = kTargetGap + k % across * (w + kTargetGap);
      int top = kTargetGap + k / across * (h + kTargetGap);
      const std::vector<Tile>& tiles = animation.frames[static_cast<size_t>(shown[static_cast<size_t>(k)])];
      fill(*image, {left, top, w, h}, kTargetBackground);

      for (int i = 0; i < static_cast<int>(tiles.size()); i++)
      {
         draw(*image, tiles[static_cast<size_t>(i)], colors, left + i % tiles_across * Tile::kSize,
              top + i / tiles_across * Tile::kSize, 0);
      }
   }

   return image;
}

int TilesetPictures::saved_by_targets() const
{
   int saved = 0;

   for (const TileAnimation& animation : tileset_->animations)
   {
      int frames = static_cast<int>(animation.frames.size()) * animation.count * kTileBytes;
      saved += (static_cast<int>(animation.targets.size()) - 1) * (frames + kAnimationBytes - kTargetBytes);
   }

   return saved;
}

} // namespace jasper
