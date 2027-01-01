/// @file
/// Tests of the map editor's actions on a small world.
#include "checks.h"
#include "editing/map_session.h"
#include "test_world.h"
#include "worlds/map_cells.h"
#include "worlds/map_groups.h"

using namespace jasper;

namespace
{

using Texts = std::vector<std::string>;

/// A session on a world of its own.
struct Editor
{
   tests::TestWorld files;
   World world{files.world()};
   MapSession session{world};
   std::string status;

   Editor()
   {
      session.listeners.status = [this](const std::string& line) { status = line; };
   }

   const json::Object& map() const
   {
      return *session.map();
   }

   Stamp::Entry shown(int layer, int x, int y) const
   {
      return session.name_of(map_cells::get_tile(map(), layer, {x, y}));
   }

   void paint(const std::string& name, const std::vector<Cell>& cells)
   {
      session.select_stamp(Stamp(name));
      session.apply(cells);
   }

   Texts listed(std::string_view key) const
   {
      return map().array(key)->texts();
   }

   Texts offered() const
   {
      Texts names;

      for (const PaletteSection& section : session.palette())
      {
         names.insert(names.end(), section.names.begin(), section.names.end());
      }

      return names;
   }
};

bool mentions(const std::string& text, std::string_view part)
{
   return text.find(part) != std::string::npos;
}

} // namespace

TEST(a_world_opens_on_its_back_layer_with_a_metatile_picked)
{
   Editor editor;
   CHECK(editor.session.layer() == 0);
   CHECK(editor.session.stamp()->names() == Texts{"ground/red"});
   CHECK(!editor.session.error());
   CHECK((editor.offered() == Texts{"ground/red", "ground/mixed"}));
}

TEST(painting_adds_chunks_and_undo_takes_them_back)
{
   Editor editor;
   editor.paint("ground/mixed", {{-1, 0}, {9, 0}});
   CHECK(editor.shown(0, -1, 0) == "ground/mixed");
   CHECK_EQUAL(2u, map_cells::chunks(editor.map()).size());
   CHECK(editor.session.undo_target()->undo_label() == "Paint");
   editor.session.undo();
   CHECK(map_cells::chunks(editor.map()).empty());
   CHECK(editor.listed("metatiles").empty());
}

TEST(a_stamp_repeats_from_the_first_cell_and_leaves_its_empty_cells_alone)
{
   Editor editor;
   editor.session.select_tool(MapTool::Rectangle);
   editor.session.select_stamp(Stamp({{"ground/red", std::nullopt}}));
   editor.session.apply(CellArea{1, 1, 4, 1}.cells());
   CHECK(editor.shown(0, 1, 1) == "ground/red");
   CHECK(!editor.shown(0, 2, 1));
   CHECK(editor.shown(0, 3, 1) == "ground/red");
   CHECK(!map_cells::is_painted(editor.map(), {2, 1}));
}

TEST(fill_stays_inside_the_area_and_the_chunk)
{
   Editor editor;
   editor.paint("ground/red", CellArea{0, 0, kChunk, 1}.cells());
   editor.session.select_tool(MapTool::Fill);
   editor.paint("ground/mixed", {{3, 0}});

   for (int x = 0; x < kChunk; x++)
   {
      CHECK(editor.shown(0, x, 0) == "ground/mixed");
   }

   CHECK(!editor.shown(0, 0, 1));
   CHECK(editor.listed("metatiles") == Texts{"ground/mixed"});
}

TEST(attributes_need_painted_cells)
{
   Editor editor;
   editor.session.select_layer(std::nullopt);
   editor.session.apply({{0, 0}});
   CHECK(mentions(editor.status, "painted cells"));
   CHECK(!editor.session.undo_target()->undo_label());
}

TEST(behaviors_join_and_leave_the_dictionary)
{
   Editor editor;
   editor.paint("ground/red", {{0, 0}});
   editor.session.select_layer(std::nullopt);
   editor.session.select_field(AttributeField::Behavior);
   editor.session.select_behavior("water");
   editor.session.apply({{0, 0}});
   CHECK((editor.listed("behaviors") == Texts{"normal", "water"}));
   CHECK(mentions(editor.session.describe({0, 0}), "water"));
   editor.session.select_behavior("normal");
   editor.session.apply({{0, 0}});
   CHECK(editor.listed("behaviors") == Texts{"normal"});
}

TEST(picking_takes_a_rectangle_of_the_map)
{
   Editor editor;
   editor.paint("ground/red", {{0, 0}});
   editor.paint("ground/mixed", {{1, 1}});
   editor.session.pick(CellArea{0, 0, 2, 2});
   const Stamp& stamp = *editor.session.stamp();
   CHECK(stamp.entry(0, 0) == "ground/red" && stamp.entry(1, 1) == "ground/mixed");
   CHECK(!stamp.entry(1, 0) && !stamp.entry(0, 1));
   editor.session.pick(Cell{1, 1});
   CHECK(editor.session.stamp()->is_single());
}

TEST(a_tileset_still_painted_cannot_be_left_out)
{
   Editor editor;
   editor.paint("ground/red", {{0, 0}});
   editor.session.set_tilesets({"extra"});
   CHECK(mentions(editor.status, "still painted"));
   CHECK(editor.listed("tilesets") == Texts{"ground"});
   editor.session.set_tilesets({"extra", "ground"});
   CHECK((editor.listed("tilesets") == Texts{"ground", "extra"}));
}

TEST(switching_the_dictionary_keeps_what_the_map_shows)
{
   Editor editor;
   editor.paint("ground/mixed", {{0, 0}});
   editor.session.set_uses_all(true);
   CHECK(editor.map().get("metatiles").is("all"));
   CHECK(editor.shown(0, 0, 0) == "ground/mixed");
   editor.session.set_uses_all(false);
   CHECK(editor.listed("metatiles") == Texts{"ground/mixed"});
   CHECK(editor.shown(0, 0, 0) == "ground/mixed");
}

TEST(a_removed_layer_leaves_the_back_layer_current)
{
   Editor editor;
   editor.session.select_layer(1);
   editor.session.remove_layer();
   CHECK_EQUAL(1u, editor.session.layers().size());
   CHECK(editor.session.layer() == 0);
}

TEST(a_layer_without_a_grid_in_a_chunk_can_be_painted)
{
   Editor editor;
   editor.paint("ground/red", {{0, 0}});
   Document& document = *editor.session.document();
   document.edit("Null grid", [&]
   {
      json::Array& chunks = *document.edit_data().edit_array("chunks");
      chunks.edit(0).edit_object()->edit_array("layers")->edit(1) = nullptr;
   });
   editor.session.refresh();
   editor.session.select_layer(1);
   editor.paint("ground/mixed", {{0, 0}});
   CHECK(editor.shown(1, 0, 0) == "ground/mixed");
}

TEST(a_new_map_is_saved_with_the_world_that_lists_it)
{
   Editor editor;
   editor.session.edit_groups("New group", [](json::Object& world) { map_groups::add(world, {}, "Towns"); });
   editor.session.add_map("town", {"ground"}, {"Towns"});
   CHECK(editor.session.map_name() == "town");
   CHECK(editor.world.dirty());
   editor.world.save_all();
   CHECK(!editor.world.dirty());

   World again(editor.files.world());
   CHECK((again.map_names() == Texts{"field", "town"}));
   CHECK(map_groups::tree(again.file().data(), again.map_names())[0].children[0].name == "town");
   CHECK(!again.compiled_map("town").error);
}

TEST(undo_after_adding_a_map_takes_it_off_the_world)
{
   Editor editor;
   editor.session.add_map("town", {"ground"}, {});
   editor.session.undo();
   CHECK(editor.world.map_names() == Texts{"field"});
   CHECK(editor.session.map_name() == "field");
}

TEST(a_broken_map_file_is_reported_and_not_shown)
{
   Editor editor;
   editor.session.add_map("other", {"ground"}, {});
   editor.world.save_all();
   editor.files.write("field.json", "{ not json");
   World world(editor.files.world());
   MapSession fresh(world);
   std::string status;
   CHECK(fresh.map_name() == "other");
   fresh.listeners.status = [&](const std::string& line) { status = line; };
   fresh.select_map("field");
   CHECK(status.starts_with("field:"));
   CHECK(fresh.map_name() == "other");
}

TEST(a_broken_tileset_says_why_and_the_map_stays_open)
{
   tests::TestWorld files;
   files.write("ground.json", "[]");
   World world(files.world());
   MapSession fresh(world);
   CHECK(fresh.map_name() == "field");
   CHECK(fresh.error().has_value());
   CHECK(fresh.palette().empty() || fresh.palette()[0].names.empty());
}

TEST(a_map_needing_a_worlds_tree_says_so)
{
   Editor editor;
   Document& document = *editor.session.document();
   document.edit("Rules", [&] { document.edit_data().set("rule_modules", json::Array()); });
   editor.session.refresh();
   CHECK(editor.session.error() == "map 'field': rule_modules needs the world's worlds tree");
}
