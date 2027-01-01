/// @file
/// Tests of the Locations tab, used as a person uses it.
#include "checks.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "world_edits/location_edits.h"
#include "world_panels/locations_panel.h"

using namespace jasper;

namespace
{

constexpr std::string_view kWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {},
   "maps": {"town": "town.json", "cave": "cave.json"}, "encounter_conditions": ["night"]})";
constexpr std::string_view kMap = R"({"schema": "capsule.map/2", "id": "any", "tilesets": [], "metatiles": [],
   "chunks": []})";
constexpr int kShortStay = 60;

/// The Studio at the Locations tab of a world with two maps.
struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};

   Open()
   {
      files.write("world.json", kWorld);
      files.write("town.json", kMap);
      files.write("cave.json", kMap);
      studio.open(files.world());
      show_tab(view(), WorldPage::kLocations);
   }

   Node view() const
   {
      return studio.page().view();
   }

   World& world() const
   {
      return *studio.world().world();
   }

   json::Object style(const std::string& name) const
   {
      json::Object styles = location_edits::styles(world().file().data());
      return styles.child(name) != nullptr ? *styles.child(name) : json::Object();
   }

   json::Object location(const std::string& key) const
   {
      json::Object locations = location_edits::locations(world().file().data());
      return locations.child(key) != nullptr ? *locations.child(key) : json::Object();
   }

   std::string place_of(const std::string& map) const
   {
      return location_edits::location_of(world(), map);
   }

   void add_wood()
   {
      host.answer(std::string("wood"));
      press(view(), LocationsPanel::kAddStyle);
   }

   void add_harbor()
   {
      host.answer(std::string("harbor"));
      host.answer(std::string("Old Harbor"));
      press(view(), LocationsPanel::kAddLocation);
   }
};

} // namespace

TEST(a_banner_style_is_made_changed_and_taken_back)
{
   Open open;
   open.add_wood();
   enter(open.view(), "Ink", "#AABBCC");
   enter_number(open.view(), "Shown for (frames)", kShortStay);
   CHECK(open.style("wood").get("ink").is("#aabbcc"));
   CHECK_EQUAL(kShortStay, open.style("wood").integer("frames", 0));

   open.studio.page().undo();
   CHECK(!open.style("wood").contains("frames"));
}

TEST(a_style_default_that_is_entered_again_makes_no_step)
{
   Open open;
   open.add_wood();
   enter_number(open.view(), "Slides in (frames)", location_edits::style_defaults().integer("slide", 0));
   CHECK_EQUAL("Add banner style", *open.studio.page().undo_label());
}

TEST(a_wrong_banner_color_is_told_and_changes_nothing)
{
   Open open;
   open.add_wood();
   enter(open.view(), "Fill", "red");
   CHECK_EQUAL("Change banner style: fill is a #rrggbb color, got 'red'", open.host.asked().back());
   CHECK(open.style("wood").empty());
}

TEST(maps_follow_a_renamed_location_in_one_step)
{
   Open open;
   open.add_harbor();
   pick(open.view(), "Location", "harbor");
   CHECK_EQUAL("harbor", open.place_of("town"));

   enter(open.view(), "Key", "port");
   CHECK_EQUAL("port", open.place_of("town"));
   CHECK(open.location("port").get("name").is("Old Harbor"));

   open.studio.page().undo();
   CHECK_EQUAL("harbor", open.place_of("town"));
   CHECK(!open.location("harbor").empty());
}

TEST(a_preview_gets_a_sequence_with_a_condition)
{
   Open open;
   open.add_harbor();
   open.host.answer(open.files.path("art/harbor.sequence.json").string());
   press(open.view(), LocationsPanel::kAddSequence);
   list_of(open.view(), LocationsPanel::kSequences).select("0");
   enter(open.view(), "When", "night");
   json::Array entries = location_edits::sequences(open.world().file().data(), "harbor");
   CHECK(entries[0].object()->get("sequence").is("art/harbor.sequence.json"));
   CHECK(entries[0].object()->texts("when") == std::vector<std::string>{"night"});

   enter(open.view(), "When", "fog");
   CHECK_EQUAL("Change preview sequence: no encounter condition 'fog' (the world's: night)",
               open.host.asked().back());

   press(open.view(), LocationsPanel::kRemoveSequence);
   CHECK(!open.location("harbor").contains("preview"));
}

TEST(the_map_of_the_locations_follows_the_map_tab_until_one_is_picked)
{
   Open open;
   open.add_harbor();
   pick(open.view(), "Map", "cave");
   pick(open.view(), "Location", "harbor");
   CHECK_EQUAL("harbor", open.place_of("cave"));
   CHECK_EQUAL("", open.place_of("town"));
}
