/// @file
/// Tests of the pictures the map view shows.
#include "checks.h"
#include "drawing/map_scene.h"
#include "test_world.h"

using namespace jasper;

namespace
{

/// The color in the middle of the top-left tile of a cell of a picture.
Rgb color_at(const PixelImage& image, int column, int row)
{
   constexpr int kInside = 2;
   size_t pixel = static_cast<size_t>((row * map_picture::kMetatile + kInside) * image.w +
                                      column * map_picture::kMetatile + kInside) * PixelImage::kPixelBytes;
   return {image.rgba[pixel], image.rgba[pixel + 1], image.rgba[pixel + 2]};
}

constexpr Rgb kRed = {255, 0, 0};
constexpr Rgb kBlack = {0, 0, 0};

} // namespace

TEST(the_map_view_shows_layers_tints_and_the_stamp)
{
   tests::TestWorld files;
   World world(files.world());
   MapSession session(world);
   session.select_stamp(Stamp("ground/red"));
   session.apply({{0, 0}, {1, 0}});
   CellArea area = {0, 0, 4, 1};

   PixelImage plain = map_scene::render_map(session, area, {});
   CHECK_EQUAL(area.w * map_picture::kMetatile, plain.w);
   CHECK(color_at(plain, 0, 0) == kRed);
   CHECK(color_at(plain, 2, 0) == kBlack);

   // The stamp under the mouse is see-through, also over an unpainted cell.
   Rgb stamped = color_at(map_scene::render_map(session, area, {{}, Cell{3, 0}}), 3, 0);
   CHECK(stamped.r > 0 && stamped.r < kRed.r && stamped.g == 0);

   session.show_layer(0, false);
   CHECK(color_at(map_scene::render_map(session, area, {}), 0, 0) == kBlack);
   session.show_layer(0, true);

   session.select_layer(std::nullopt);
   session.apply({{1, 0}});
   Rgb blocked = color_at(map_scene::render_map(session, area, {}), 1, 0);
   CHECK(blocked.r == kRed.r && blocked.g > 0);
   session.show_attributes(false);
   CHECK(color_at(map_scene::render_map(session, area, {}), 1, 0) == kRed);
}

TEST(the_border_view_shows_the_pattern_without_its_phase)
{
   tests::TestWorld files;
   World world(files.world());
   MapSession session(world);
   session.resize_border(2, 1);
   session.select_stamp(Stamp("ground/red"));
   session.paint_border({{1, 0}});
   PixelImage picture = map_scene::render_border(session, {});
   CHECK_EQUAL(2 * map_picture::kMetatile, picture.w);
   CHECK(color_at(picture, 0, 0) == kBlack);
   CHECK(color_at(picture, 1, 0) == kRed);
}
