/// @file
/// Pictures of a compiled tileset: its sheets, blocks of tiles, metatiles and animations.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/compiled_map.h"
#include "compilers/images.h"
#include "compilers/tileset.h"
#include "json/value.h"
#include "tilesets/tileset_edits.h"

namespace jasper
{

class TilesetPictures
{
public:
   /// @param preview  the tileset's metatiles as a map, or null when it has none
   /// @param bank     the palette bank a fixed tileset's sheets are shown in
   TilesetPictures(std::shared_ptr<const Tileset> tileset, std::shared_ptr<const CompiledMap> preview, int bank);

   const Tileset& tileset() const;

   /// A whole sheet, or null when the tileset has none of that name.
   std::shared_ptr<const PixelImage> sheet(const std::string& name) const;

   /// Rows of tile references beside and below each other.
   PixelImage block(const tileset_edits::TileRows& rows) const;

   /// A metatile as the manifest has it, also one that does not compile.
   PixelImage metatile(const json::Object& metatile) const;

   /// The compiled metatiles, in the manifest's order.
   std::vector<std::shared_ptr<const PixelImage>> metatiles() const;

   /// The frame each target of an animation shows at a time.
   /// @param time  in screen frames
   static std::vector<int> frames_at(const TileAnimation& animation, int time);

   /// Every target's tiles at a time, or null without the frames' sheet.
   /// @param bank  the palette bank they are shown in (nothing: the one of the sheets)
   std::shared_ptr<const PixelImage> targets(const TileAnimation& animation, const std::string& frame_sheet,
                                             std::optional<int> bank, int time) const;

   /// Bytes of ROM saved by animations showing their frames in several places, against an animation for each.
   int saved_by_targets() const;

private:
   Bank colors_of(const Sheet& sheet, int bank) const;

   std::shared_ptr<const Tileset> tileset_;
   std::shared_ptr<const CompiledMap> preview_;
   int bank_;
};

} // namespace jasper
