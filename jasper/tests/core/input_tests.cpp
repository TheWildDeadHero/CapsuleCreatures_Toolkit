/// @file
/// Tests of mouse drags and the palette's layout.
#include <algorithm>
#include <cstdlib>

#include "checks.h"
#include "editing/map_stroke.h"
#include "editing/palette.h"

using namespace jasper;

TEST(a_fast_drag_skips_no_cell)
{
   MapStroke stroke({0, 0}, false);
   stroke.extend({5, -2});
   stroke.extend({5, -2});
   std::vector<Cell> cells = stroke.cells();
   CHECK(cells.front() == Cell(0, 0));
   CHECK(cells.back() == Cell(5, -2));

   for (size_t i = 1; i < cells.size(); i++)
   {
      CHECK_EQUAL(1, std::max(std::abs(cells[i].x - cells[i - 1].x), std::abs(cells[i].y - cells[i - 1].y)));
   }
}

TEST(a_rectangle_starts_at_its_top_left_whichever_way_it_was_dragged)
{
   MapStroke stroke({3, 3}, true);
   stroke.extend({1, 2});
   CHECK(stroke.area() == CellArea(1, 2, 3, 2));
   CHECK(stroke.cells().front() == Cell(1, 2));
}

TEST(the_palette_finds_pictures_and_rectangles)
{
   PaletteLayout layout({{"a", {"a/0", "a/1", "a/2", "a/3"}}, {"b", {"b/0"}}}, PaletteLayout::kPicture * 3 + 10);
   CHECK_EQUAL(3, layout.columns());
   CHECK_EQUAL(5u, layout.pictures().size());

   for (const PalettePicture& picture : layout.pictures())
   {
      std::optional<PalettePosition> found = layout.position_at(picture.x + 1, picture.y + 1);
      CHECK(found && layout.name_at(*found) == *picture.name);
   }

   CHECK(!layout.position_at(PaletteLayout::kPicture * 2, PaletteLayout::kPicture * 1.5));
   std::optional<Stamp> block = layout.stamp_between({0, 0, 0}, {0, 1, 1});
   CHECK(block && block->names() == std::vector<std::string>({"a/0", "a/1", "a/3"}));
   CHECK(!layout.stamp_between({0, 0, 0}, {1, 0, 0}));
}
