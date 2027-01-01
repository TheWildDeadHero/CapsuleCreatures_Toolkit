/// @file
/// See map_scene.h.
#include "drawing/map_scene.h"

#include <algorithm>

#include "worlds/map_border.h"
#include "worlds/map_cells.h"
#include "worlds/map_layers.h"

namespace jasper::map_scene
{

namespace
{

using map_picture::kMetatile;

/// Opacity of the layers in front of the current one while they are faded, and of the stamp under the mouse.
constexpr uint8_t kFadedAlpha = 89;
constexpr uint8_t kStampAlpha = 153;

/// One channel of a color put over another one.
uint8_t mixed(uint8_t over, uint8_t under, int alpha)
{
   constexpr int kSolid = PixelImage::kOpaque;
   return static_cast<uint8_t>((over * alpha + under * (kSolid - alpha)) / kSolid);
}

/// A picture made of whole cells.
class CellPainter
{
public:
   CellPainter(const CellArea& area, const MetatileAtlas& atlas) :
      area_(area), atlas_(atlas), image_(PixelImage::blank(area.w * kMetatile, area.h * kMetatile))
   {
   }

   void fill(Rgb color)
   {
      for (size_t pixel = 0; pixel < image_.count(); pixel++)
      {
         image_.set(pixel, color);
      }
   }

   void shade(Cell cell, const Tint& tint)
   {
      if (!area_.contains(cell))
      {
         return;
      }

      for (int y = 0; y < kMetatile; y++)
      {
         uint8_t* pixel = row(cell, y);

         for (int x = 0; x < kMetatile; x++, pixel += PixelImage::kPixelBytes)
         {
            put(pixel, tint.color.r, tint.color.g, tint.color.b, tint.alpha);
         }
      }
   }

   /// Draws a metatile's picture from the atlas.
   void draw(Cell cell, const std::optional<std::string>& name, uint8_t alpha)
   {
      if (!area_.contains(cell))
      {
         return;
      }

      const PixelImage& sheet = atlas_.image();
      Cell corner = atlas_.corner_of(name);

      for (int y = 0; y < kMetatile; y++)
      {
         uint8_t* pixel = row(cell, y);
         const uint8_t* source = sheet.rgba.data() +
                                 static_cast<size_t>((corner.y + y) * sheet.w + corner.x) * PixelImage::kPixelBytes;

         for (int x = 0; x < kMetatile; x++)
         {
            // The atlas' pixels are either solid or empty.
            if (source[PixelImage::kAlpha] != 0)
            {
               put(pixel, source[0], source[PixelImage::kGreen], source[PixelImage::kBlue], alpha);
            }

            pixel += PixelImage::kPixelBytes;
            source += PixelImage::kPixelBytes;
         }
      }
   }

   PixelImage take()
   {
      return std::move(image_);
   }

private:
   uint8_t* row(Cell cell, int y)
   {
      int top = (cell.y - area_.y) * kMetatile + y;
      int left = (cell.x - area_.x) * kMetatile;
      return image_.rgba.data() + static_cast<size_t>(top * image_.w + left) * PixelImage::kPixelBytes;
   }

   static void put(uint8_t* pixel, uint8_t r, uint8_t g, uint8_t b, int alpha)
   {
      pixel[0] = mixed(r, pixel[0], alpha);
      pixel[PixelImage::kGreen] = mixed(g, pixel[PixelImage::kGreen], alpha);
      pixel[PixelImage::kBlue] = mixed(b, pixel[PixelImage::kBlue], alpha);
   }

   CellArea area_;
   const MetatileAtlas& atlas_;
   PixelImage image_;
};

} // namespace

std::optional<Tint> attribute_tint(const MapSession& session, int64_t cell)
{
   int64_t value = attribute_cell::get(cell, session.field());

   switch (session.field())
   {
   case AttributeField::Collision:
      return value != 0 ? std::optional(view_colors::kBlocked) : std::nullopt;

   case AttributeField::Encounter:
   case AttributeField::Slot:
      return attribute_cell::get(cell, AttributeField::Encounter) != 0 ? std::optional(view_colors::kEncounter)
                                                                       : std::nullopt;

   case AttributeField::Behavior:
      return value != 0 ? std::optional(view_colors::kBehaviors[static_cast<size_t>(value - 1) %
                                                                view_colors::kBehaviors.size()])
                        : std::nullopt;

   default:
      return std::nullopt;
   }
}

Rgb backdrop_of(const json::Object& map)
{
   return Rgb::parse(map.get("backdrop")).value_or(Rgb{});
}

PixelImage render_map(const MapSession& session, const CellArea& area, const MapOverlay& overlay)
{
   CellPainter painter(area, session.atlas());
   const json::Object* map = session.map();
   painter.fill(map != nullptr ? backdrop_of(*map) : Rgb{});

   if (map == nullptr)
   {
      return painter.take();
   }

   /// A cell with the chunk it is in and its attributes, looked up once for all layers.
   struct Seen
   {
      Cell cell;
      const json::Object* chunk;
      std::optional<int64_t> attributes;
   };

   map_cells::ChunkIndex chunks = map_cells::chunk_index(*map);
   std::vector<Seen> cells;

   for (Cell cell : area.cells())
   {
      auto found = chunks.find(chunk_of(cell));
      const json::Object* chunk = found != chunks.end() ? found->second : nullptr;
      cells.push_back({cell, chunk, map_cells::attribute_in(chunk, cell)});
   }

   MapBorder border = MapBorder::of(*map);

   // Back to front; a cell's tiles never reach another cell, so whole layers can follow each other.
   for (int layer : map_layers::draw_order(*map))
   {
      if (!session.is_shown(layer))
      {
         continue;
      }

      uint8_t alpha = session.is_faded(layer) ? kFadedAlpha : PixelImage::kOpaque;
      const MapBorder::LayerPattern& pattern = border.patterns[static_cast<size_t>(layer)];

      for (const Seen& seen : cells)
      {
         std::optional<int> tile = seen.attributes ? map_cells::tile_in(seen.chunk, layer, seen.cell)
                                                   : pattern[border.position_at(seen.cell)];

         if (tile)
         {
            painter.draw(seen.cell, session.name_of(tile), seen.attributes ? alpha : PixelImage::kOpaque);
         }
      }
   }

   const MapExtra* marked = session.marked();

   for (const Seen& seen : cells)
   {
      if (!seen.attributes)
      {
         painter.shade(seen.cell, view_colors::kBorderShade);
      }
      else if (session.attributes_shown() && marked == nullptr)
      {
         if (std::optional<Tint> tint = attribute_tint(session, *seen.attributes))
         {
            painter.shade(seen.cell, *tint);
         }
      }
   }

   MapMarks marks = marked != nullptr ? marked->marks(session) : MapMarks();

   for (const Seen& seen : cells)
   {
      if (auto mark = marks.find(seen.cell); mark != marks.end())
      {
         float alpha = mark->second.opacity * static_cast<float>(PixelImage::kOpaque);
         painter.shade(seen.cell, {mark->second.color, static_cast<uint8_t>(alpha)});
      }
   }

   for (Cell cell : overlay.stroke)
   {
      painter.shade(cell, view_colors::kStrokeShade);
   }

   if (const Stamp* stamp = session.active_stamp(); stamp != nullptr && overlay.stamp_corner)
   {
      // Paint puts the whole stamp down; the other tools begin with its first metatile.
      Cell corner = *overlay.stamp_corner;
      bool is_whole = session.tool() == MapTool::Paint;
      CellArea covered = {corner.x, corner.y, is_whole ? stamp->w() : 1, is_whole ? stamp->h() : 1};

      for (Cell cell : covered.cells())
      {
         if (const Stamp::Entry& name = stamp->at(corner, cell))
         {
            painter.draw(cell, name, kStampAlpha);
         }
      }
   }

   return painter.take();
}

PixelImage render_border(const MapSession& session, const std::vector<Cell>& stroke)
{
   const json::Object* map = session.map();

   if (map == nullptr)
   {
      return PixelImage::blank(kMetatile, kMetatile);
   }

   MapBorder border = MapBorder::of(*map);
   CellPainter painter(border.area(), session.atlas());
   painter.fill(backdrop_of(*map));

   for (int layer : map_layers::draw_order(*map))
   {
      if (!session.is_shown(layer) && session.layer() != layer)
      {
         continue;
      }

      for (Cell cell : border.area().cells())
      {
         if (std::optional<int> tile = border.patterns[static_cast<size_t>(layer)][border.position_at(
                {cell.x - border.phase_x, cell.y - border.phase_y})])
         {
            painter.draw(cell, session.name_of(tile), PixelImage::kOpaque);
         }
      }
   }

   for (Cell cell : stroke)
   {
      painter.shade(cell, view_colors::kStrokeShade);
   }

   return painter.take();
}

} // namespace jasper::map_scene
