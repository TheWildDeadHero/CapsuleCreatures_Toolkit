/// @file
/// Tests of the World page and its Regions tab, used as a person uses them: through what the page shows.
#include "checks.h"
#include "errors.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "world_panels/regions_panel.h"
#include "worlds/world_regions.h"

using namespace jasper;

namespace
{

constexpr std::string_view kWorld = R"(
{"schema": "capsule.world/1", "id": "test", "behaviors": [{"name": "normal"}, {"name": "water"}],
 "tilesets": {"ground": "ground.json", "extra": "extra.json"},
 "maps": {"field": "field.json", "cave": "cave.json"}, "map_kinds": ["town", "indoors"],
 "start": {"map": "field", "x": 0, "y": 0},
 "worlds": [{"name": "land", "regions": [{"name": "North", "subregions": [
    {"name": "North", "maps": ["field", "cave"]}, {"name": "Depths", "maps": []}]}]}]})";

constexpr std::string_view kMapText = R"(
{"schema": "capsule.map/2", "id": "cave", "tilesets": ["ground"], "layers": [{"bg": 3, "priority": 3}],
 "metatiles": ["ground/red"], "chunks": [], "border": {"size": [1, 1], "layers": [["ground/red"]]}})";

/// The Studio with a small game, on its Regions tab.
struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};

   Open()
   {
      files.write("world.json", kWorld);
      files.write("field.json", kMapText);
      files.write("cave.json", kMapText);
      studio.open(files.world());
      show_tab(view(), WorldPage::kRegions);
   }

   Node view() const
   {
      return studio.page().view();
   }

   World& world() const
   {
      return *studio.world().world();
   }

   const json::Object& data() const
   {
      return world().file().data();
   }

   void choose(const std::string& id) const
   {
      list_of(view(), RegionsPanel::kTree).select(id);
   }

   /// A rule's row: its value and where it comes from.
   std::string row(const std::string& rule, const std::string& key = RegionsPanel::kRules, bool choose_it = false) const
   {
      TableNode table = table_of(view(), key);

      for (size_t i = 0; i < table.rows.size(); i++)
      {
         if (table.rows[i][1].text == rule)
         {
            if (choose_it)
            {
               table.select(static_cast<int>(i));
            }

            return table.rows[i][2].text + " " + table.rows[i][3].text;
         }
      }

      return "missing";
   }

   void choose_rule(const std::string& rule, const std::string& key = RegionsPanel::kRules) const
   {
      constexpr bool kChooseIt = true;
      row(rule, key, kChooseIt);
   }

   bool was_told(const std::string& part) const
   {
      return !host.asked().empty() && host.asked().back().find(part) != std::string::npos;
   }
};

} // namespace

TEST(a_rule_set_on_a_region_reaches_its_maps)
{
   Open open;
   open.choose("region North");
   open.choose_rule("kind");
   enter(open.view(), "Value here", "town");
   CHECK_EQUAL("\"town\" here", open.row("kind"));

   open.choose("map cave");
   CHECK_EQUAL("\"town\" region 'North'", open.row("kind"));
   CHECK(open.world().resolved_map("cave").get("kind").is("town"));

   open.choose("region North");
   enter(open.view(), "Value here", "");
   CHECK_EQUAL("- ", open.row("kind"));
}

TEST(a_rule_the_build_refuses_changes_nothing)
{
   Open open;
   json::Object before = open.data();
   open.choose("region North");
   open.choose_rule("kind");
   enter(open.view(), "Value here", "harbor");
   CHECK(before == open.data());
   CHECK(!open.studio.dirty());
   CHECK(open.was_told("is not one of the world's map_kinds (town, indoors)"));
}

TEST(a_map_sets_an_advanced_rule_and_undo_takes_it_back)
{
   Open open;
   open.choose("map cave");
   tick(open.view(), "Advanced configuration", true);
   open.choose_rule("transition", RegionsPanel::kMapRules);
   enter(open.view(), "Map's own value", "mosaic");
   CHECK_EQUAL("\"mosaic\" map", open.row("transition", RegionsPanel::kMapRules));
   CHECK_EQUAL("Map rule", open.studio.page().undo_label().value_or(""));

   open.studio.page().undo();
   CHECK(!open.world().map("cave").data().contains("transition"));
}

TEST(levels_are_added_filled_and_removed)
{
   Open open;
   open.choose("region North");
   open.host.answer("Shore");
   press(open.view(), "Add subregion...");
   open.choose("map cave");
   pick(open.view(), "Subregion", "Shore");
   press(open.view(), "Move");
   CHECK_EQUAL("Shore", world_regions::place_of(open.data(), "cave").subregion);

   open.choose("subregion Shore");
   press(open.view(), "Remove");
   CHECK(open.was_told("cave"));

   open.choose("subregion Depths");
   press(open.view(), "Remove");
   CHECK_EQUAL(size_t{2}, world_regions::levels(open.data(), LevelKind::Subregion).size());
}

TEST(shown_names_of_levels_repeat_only_when_allowed)
{
   Open open;

   for (const char* level : {"subregion North", "subregion Depths"})
   {
      open.choose(level);
      enter(open.view(), "Shown name", "The north");
   }

   CHECK(open.was_told("'The north'"));
   tick(open.view(), "Advanced configuration", true);
   tick(open.view(), "Shown names may repeat", true);
   enter(open.view(), "Shown name", "The north");
   const json::Object* depths = world_regions::find(open.data(), {LevelKind::Subregion, "Depths"});
   CHECK_EQUAL("The north", world_regions::label_of(*depths).value_or(""));
}

TEST(a_disabled_control_cannot_be_used)
{
   Open open;
   CHECK(tests::throws<DocumentError>([&] { press(open.view(), "Rename..."); }));
   CHECK(tests::throws<DocumentError>([&] { press(open.view(), "No such button"); }));
}

TEST(a_world_without_a_tree_builds_one)
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio(&host);
   studio.open(files.world());
   show_tab(studio.page().view(), WorldPage::kRegions);
   press(studio.page().view(), "From map groups");
   CHECK(world_regions::has_tree(studio.world().world()->file().data()));
   studio.save_all();
   CHECK(!studio.dirty());
}
