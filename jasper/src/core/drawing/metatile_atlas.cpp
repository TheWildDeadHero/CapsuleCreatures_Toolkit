/// @file
/// See metatile_atlas.h.
#include "drawing/metatile_atlas.h"

namespace jasper
{

namespace
{

constexpr Rgb kMissingPicture = {255, 0, 255};

} // namespace

MetatileAtlas::MetatileAtlas(const std::vector<std::shared_ptr<const CompiledMap>>& sources)
{
   size_t count = 1;

   for (const auto& source : sources)
   {
      count += source->dictionary.size();
   }

   int rows = (static_cast<int>(count) + kColumns - 1) / kColumns;
   image_ = PixelImage::blank(kColumns * map_picture::kMetatile, rows * map_picture::kMetatile);

   for (Cell pixel : CellArea{0, 0, map_picture::kMetatile, map_picture::kMetatile}.cells())
   {
      image_.set(static_cast<size_t>(pixel.y * image_.w + pixel.x), kMissingPicture);
   }

   for (const auto& source : sources)
   {
      for (size_t id = 0; id < source->dictionary.size(); id++)
      {
         int slot = static_cast<int>(slots_.size()) + 1;

         if (slots_.try_emplace(source->dictionary[id], slot).second)
         {
            Cell at = corner(slot);
            map_picture::draw_metatile(image_, at.x, at.y, {source->tiles, source->palettes}, source->metatiles[id]);
         }
      }
   }
}

const PixelImage& MetatileAtlas::image() const
{
   return image_;
}

bool MetatileAtlas::contains(const std::string& name) const
{
   return slots_.contains(name);
}

Cell MetatileAtlas::corner_of(const std::optional<std::string>& name) const
{
   auto found = name ? slots_.find(*name) : slots_.end();
   return corner(found != slots_.end() ? found->second : 0);
}

Cell MetatileAtlas::corner(int slot)
{
   return {slot % kColumns * map_picture::kMetatile, slot / kColumns * map_picture::kMetatile};
}

} // namespace jasper
