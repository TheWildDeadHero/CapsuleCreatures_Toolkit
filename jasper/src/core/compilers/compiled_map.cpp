/// @file
/// See compiled_map.h.
#include "compilers/compiled_map.h"

namespace jasper
{

uint16_t CompiledMap::metatile_at(size_t layer, Cell cell) const
{
   auto found = chunk_index.find(chunk_of(cell));

   if (found != chunk_index.end())
   {
      const CompiledChunk& chunk = chunks[found->second];

      if (chunk.cells[index_in_chunk(cell)] != kUnpainted)
      {
         return chunk.layers[layer][index_in_chunk(cell)];
      }
   }

   // Elsewhere the border pattern repeats, shifted by its phase.
   int column = wrap(cell.x + border_area.x, border_area.w);
   int row = wrap(cell.y + border_area.y, border_area.h);
   return border[layer][static_cast<size_t>(row * border_area.w + column)];
}

} // namespace jasper
