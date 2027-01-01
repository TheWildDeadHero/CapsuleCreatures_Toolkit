/// @file
/// Tests of the tileset editor, used as a person uses it, on a small world written to a temporary folder.
#include <array>
#include <optional>

#include "checks.h"
#include "compilers/png_file.h"
#include "drawing/map_picture.h"
#include "json/json_text.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"
#include "tilesets/fixed_place_panel.h"
#include "tilesets/tile_animation_panel.h"
#include "tilesets/tileset_panel.h"

using namespace jasper;

namespace
{

using Kind = PictureEvent::Kind;

constexpr std::string_view kEmptyWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {}, "maps": {}})";

/// Colors of the test sheet's tiles, row by row; nothing: transparent.
constexpr std::array<std::optional<Rgb>, 8> kTiles = {{
   Rgb{255, 0, 0}, Rgb{0, 255, 0}, {}, {},
   Rgb{0, 0, 255}, Rgb{255, 255, 0}, {}, {},
}};
constexpr int kColumns = 4;

PixelImage test_sheet()
{
   constexpr int kRows = static_cast<int>(kTiles.size()) / kColumns;
   PixelImage image = PixelImage::blank(kColumns * Tile::kSize, kRows * Tile::kSize);

   for (int pixel = 0; pixel < static_cast<int>(image.count()); pixel++)
   {
      int tile = pixel / image.w / Tile::kSize * kColumns + pixel % image.w / Tile::kSize;

      if (const auto& color = kTiles[static_cast<size_t>(tile)])
      {
         image.set(static_cast<size_t>(pixel), *color);
      }
   }

   return image;
}

/// The Studio with an empty world, on its Tileset tab.
struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};

   Open()
   {
      files.write("world.json", kEmptyWorld);
      png::write(files.path("grass.png"), test_sheet());
      studio.open(files.world());
      show_tab(view(), WorldPage::kTileset);
   }

   Node view() const
   {
      return studio.page().view();
   }

   const json::Object& data() const
   {
      return studio.world().world()->tileset("land").data();
   }

   void use(const char* picture, const std::vector<PictureEvent>& events) const
   {
      for (const PictureEvent& event : events)
      {
         picture_of(view(), picture).on_event(event);
      }
   }

   void make_tileset()
   {
      host.answer(std::string("land"));
      press(view(), "New tileset...");
      host.answer(files.path("grass.png").string());
      press(view(), "Import sheet image...");
   }

   /// Picks the block of the sheet's four colored tiles.
   void pick_block() const
   {
      use(TilesetPanel::kSheet, {{Kind::Press, 1, 1}, {Kind::Drag, 9, 9}, {Kind::Release, 9, 9}});
   }

   /// The tiles of the first metatile.
   std::string tiles() const
   {
      return json::format_flat(*data().array("metatiles")->objects().front()->array("tiles"));
   }

   const json::Object& sheet() const
   {
      return *data().array("sheets")->objects().front();
   }

   const json::Object& animation() const
   {
      return *data().array("animations")->objects().front();
   }
};

} // namespace

TEST(a_sheet_becomes_metatiles)
{
   Open open;
   open.make_tileset();
   press(open.view(), "Metatiles from sheet blocks");
   CHECK_EQUAL(size_t{1}, open.data().array("metatiles")->size());
   CHECK_EQUAL(R"(["grass:0", "grass:1", "grass:4", "grass:5"])", open.tiles());

   GalleryNode gallery = gallery_of(open.view(), TilesetPanel::kMetatiles);
   CHECK_EQUAL("grass_0_0", gallery.items.front().id);
   CHECK(gallery.items.front().image != nullptr);
   CHECK(gallery.items.front().image->rgba[0] > 0);
}

TEST(an_imported_sheet_is_written_with_the_world)
{
   Open open;
   open.make_tileset();
   CHECK(!std::filesystem::exists(open.files.path("tilesets/sheets/grass.png")));
   open.studio.save_all();
   CHECK(png::read(open.files.path("tilesets/sheets/grass.png")).rgba == test_sheet().rgba);
   CHECK(!open.studio.page().dirty());
}

TEST(a_block_is_stamped_mirrored_and_cleared)
{
   Open open;
   open.make_tileset();
   open.pick_block();
   tick(open.view(), "Flip H", true);
   open.use(TilesetPanel::kMaker, {{Kind::Press, 0, 0}, {Kind::Release, 0, 0}});
   CHECK_EQUAL(R"(["grass:1h", "grass:0h", "grass:5h", "grass:4h"])", open.tiles());

   open.use(TilesetPanel::kMaker, {{Kind::Hover, 0, 9}, {Kind::Key, 0, 9, false, "v"}, {Kind::Leave}});
   CHECK_EQUAL(R"(["grass:1h", "grass:0h", "grass:5hv", "grass:4h"])", open.tiles());

   open.use(TilesetPanel::kMaker, {{Kind::Press, 0, 0, true}, {Kind::Drag, 9, 0}, {Kind::Release, 9, 0}});
   CHECK_EQUAL(R"([null, null, "grass:5hv", "grass:4h"])", open.tiles());

   open.studio.page().undo();
   CHECK_EQUAL(R"(["grass:1h", "grass:0h", "grass:5hv", "grass:4h"])", open.tiles());
}

TEST(a_block_past_the_edge_is_cut_off)
{
   Open open;
   open.make_tileset();
   open.pick_block();
   open.use(TilesetPanel::kMaker, {{Kind::Press, 9, 9}, {Kind::Release, 9, 9}});
   CHECK_EQUAL(R"([null, null, null, "grass:0"])", open.tiles());
}

TEST(tiles_dropped_on_the_list_make_a_new_metatile)
{
   Open open;
   open.make_tileset();
   open.pick_block();
   std::optional<Carried> carried = picture_of(open.view(), TilesetPanel::kSheet).carry();
   CHECK(carried.has_value());
   CHECK_EQUAL(map_picture::kMetatile, carried->image.w);
   CHECK(gallery_of(open.view(), TilesetPanel::kMetatiles).drop(carried->text));
   CHECK(gallery_of(open.view(), TilesetPanel::kMetatiles).drop(carried->text));
   CHECK_EQUAL("metatile_2", gallery_of(open.view(), TilesetPanel::kMetatiles).items.back().id);
   CHECK(!picture_of(open.view(), TilesetPanel::kMaker).drop("something else", 0, 0));
}

TEST(a_color_of_a_sheet_is_made_transparent)
{
   Open open;
   open.make_tileset();
   tick(open.view(), "Pick from sheet", true);
   open.use(TilesetPanel::kSheet, {{Kind::Press, 1, 1}});
   CHECK_EQUAL("#ff0000", open.sheet().text_or("transparent", ""));

   press(open.view(), "None");
   CHECK(!open.sheet().contains("transparent"));

   open.host.answer(std::string("#00ff00"));
   press(open.view(), "Choose...");
   CHECK_EQUAL("#00ff00", open.sheet().text_or("transparent", ""));
}

TEST(an_animation_gets_targets_and_loses_them)
{
   Open open;
   open.make_tileset();
   show_tab(open.view(), TilesetPanel::kAnimations);
   press(open.view(), "Add");
   enter_number(open.view(), "Period", 8);
   enter(open.view(), "Phase", "20");
   CHECK_EQUAL(R"({"name": "animation", "frames": "grass", "tiles": "grass:0", "period": 8, "phase": 7})",
               json::format_flat(open.animation()));

   press(open.view(), "Add target");
   table_of(open.view(), TileAnimationPanel::kTargets).commit(1, 1, "3");
   CHECK_EQUAL(R"([{"tiles": "grass:0", "phase": 7}, {"tiles": "grass:1", "offset": 3}])",
               json::format_flat(open.animation().get("targets")));
   CHECK(picture_of(open.view(), TileAnimationPanel::kPreview).image != nullptr);

   press(open.view(), "Play");
   open.host.run_waiting();
   press(open.view(), "Pause");
   table_of(open.view(), TileAnimationPanel::kTargets).select(1);
   press(open.view(), "Remove target");
   CHECK_EQUAL("name frames period tiles phase", join(open.animation().keys(), " "));

   press(open.view(), "Remove");
   CHECK(!open.data().contains("animations"));
}

TEST(a_tileset_with_plain_sheets_does_not_become_fixed)
{
   Open open;
   open.make_tileset();
   press(open.view(), "Make fixed placement");
   CHECK(open.host.asked().back().starts_with("Make fixed: only an empty tileset"));
   CHECK(!open.data().contains("place"));
}

TEST(a_fixed_tileset_gets_banks_and_entries)
{
   Open open;
   open.host.answer(std::string("land"));
   press(open.view(), "New tileset...");
   press(open.view(), "Make fixed placement");
   enter_number(open.view(), "First tile", 32);
   enter_number(open.view(), "Banks owned", 2);
   open.host.answer(std::string("#112233"));
   open.use(FixedPlacePanel::kBanks, {{Kind::Press, 3, 1}});
   CHECK_EQUAL(size_t{2}, open.data().array("palettes")->size());
   CHECK((*(*open.data().array("palettes"))[1].array())[3].is("#112233"));

   press(open.view(), "New");
   tick(open.view(), FixedPlacePanel::key(1, "H"), true);
   enter_number(open.view(), FixedPlacePanel::key(2, "Bank"), 5);
   CHECK_EQUAL("[32, 1056, 20512, 32]",
               json::format_flat(open.data().array("metatiles")->objects().front()->get("entries")));

   press(open.view(), "Remove last bank");
   CHECK_EQUAL(size_t{1}, open.data().array("palettes")->size());
}
