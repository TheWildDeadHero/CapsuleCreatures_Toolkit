/// @file
/// See grid_sheet.h.
#include "assets/sprites/grid_sheet.h"

#include <algorithm>
#include <filesystem>
#include <string>

#include "assets/sprites/grid_sprite.h"
#include "assets/sprites/sprite_steps.h"
#include "compilers/png_file.h"
#include "documents/document_images.h"
#include "errors.h"
#include "text.h"

namespace jasper::grid_sheet
{

namespace
{

std::filesystem::path sheet_path(const Document& manifest, const json::Object& grid)
{
   return manifest.path().parent_path() / grid.child("grid")->text_or("image", "");
}

/// The first of a row's pixels in an image.
ptrdiff_t place(int x, int y, int w)
{
   return static_cast<ptrdiff_t>(y) * w + x;
}

} // namespace

Blocks read(const Document& manifest, const json::Object& grid)
{
   IndexedImage sheet;

   try
   {
      sheet = png::read_indices(sheet_path(manifest, grid));
   }
   catch (const StudioError& e)
   {
      throw DocumentError(e.what());
   }

   SpriteSize size = sprite_steps::size_of(grid);
   auto columns = static_cast<int>(grid_sprite::columns(grid));
   auto rows = static_cast<int>(grid_sprite::rows(grid).size());

   if (sheet.w < size.w * columns || sheet.h < size.h * rows)
   {
      throw DocumentError(message("the grid sheet is ", sheet.w, "x", sheet.h, ", smaller than ", columns, " x ", rows,
                                  " frames of ", size.text()));
   }

   Blocks blocks(static_cast<size_t>(rows), std::vector<Block>(static_cast<size_t>(columns)));

   for (int row = 0; row < rows; row++)
   {
      for (int column = 0; column < columns; column++)
      {
         Block& block = blocks[static_cast<size_t>(row)][static_cast<size_t>(column)];

         for (int y = 0; y < size.h; y++)
         {
            auto first = sheet.indices.begin() + place(column * size.w, row * size.h + y, sheet.w);
            block.insert(block.end(), first, first + size.w);
         }
      }
   }

   return blocks;
}

void write(const Document& manifest, json::Object& grid, const Blocks& blocks)
{
   std::filesystem::path old = sheet_path(manifest, grid);
   SpriteSize size = sprite_steps::size_of(grid);
   IndexedImage image = {size.w * static_cast<int>(blocks.front().size()), size.h * static_cast<int>(blocks.size()),
                         {}};

   for (const std::vector<Block>& row : blocks)
   {
      for (int y = 0; y < size.h; y++)
      {
         for (const Block& block : row)
         {
            auto first = block.begin() + place(0, y, size.w);
            image.indices.insert(image.indices.end(), first, first + size.w);
         }
      }
   }

   json::Object& sheet = *grid.edit_child("grid");
   std::string folder = std::filesystem::path(sheet.text_or("image", "")).parent_path().generic_string();
   std::string relative = document_images::unique_path(manifest, folder.empty() ? "." : folder,
                                                       old.stem().string() + "_grid");
   png::write(manifest.path().parent_path() / relative, image, png::read_palette(old));
   sheet.set("image", relative);
}

Block mirrored(Block block, int w)
{
   for (auto row = block.begin(); row != block.end(); row += w)
   {
      std::reverse(row, row + w);
   }

   return block;
}

} // namespace jasper::grid_sheet
