/// @file
/// Tests of the Field tab, used as a person uses it.
#include "checks.h"
#include "compilers/world_rules.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "world_edits/field_edits.h"
#include "world_panels/field_panel.h"

using namespace jasper;

namespace
{

constexpr int kLitColumn = 1;
constexpr int kFadeOutColumn = 2;
constexpr std::string_view kWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {},
   "maps": {"cave": "cave.json"}, "map_tags": ["dark"], "object_kinds": ["bush"]})";
constexpr std::string_view kCave = R"({"schema": "capsule.map/2", "id": "cave", "tilesets": [], "metatiles": [],
   "chunks": [], "tags": ["dark"]})";
constexpr std::string_view kProject = R"({"schema": "capsule.project/1", "maps": "world.json",
   "battle": "battle.json"})";
constexpr std::string_view kBattle = R"({"schema": "capsule.battle/1", "structure": "structure.json"})";
constexpr std::string_view kStructure = R"({"schema": "capsule.structure/1",
   "field_actions": [{"name": "cut", "script": "cut", "target": {"object": "bush"}}]})";

/// The Studio at the Field tab of a world with one dark map.
struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};

   Open()
   {
      files.write("world.json", kWorld);
      files.write("cave.json", kCave);
      studio.open(files.world());
      show_tab(view(), WorldPage::kField);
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

   const json::Object& cave() const
   {
      return world().map("cave").data();
   }

   void press_and_name(const std::string& key, const std::string& name)
   {
      host.answer(name);
      press(view(), key);
   }
};

} // namespace

TEST(a_renamed_tag_is_renamed_in_the_maps_as_one_step)
{
   Open open;
   list_of(open.view(), field_edits::kMapTags).select("dark");
   open.press_and_name("rename map tag", "gloomy");
   CHECK(open.data().texts(field_edits::kMapTags) == std::vector<std::string>{"gloomy"});
   CHECK(open.cave().texts("tags") == std::vector<std::string>{"gloomy"});

   open.studio.page().undo();
   CHECK(open.data().texts(field_edits::kMapTags) == std::vector<std::string>{"dark"});
   CHECK(open.cave().texts("tags") == std::vector<std::string>{"dark"});
}

TEST(a_tag_goes_once_no_map_carries_it)
{
   Open open;
   list_of(open.view(), field_edits::kMapTags).select("dark");
   press(open.view(), "remove map tag");
   CHECK_EQUAL("Remove map tag: 'dark' is used by cave", open.host.asked().back());

   list_of(open.view(), FieldPanel::kMapTags).tick("dark", false);
   press(open.view(), "remove map tag");
   CHECK(open.data().array(field_edits::kMapTags)->empty());
}

TEST(the_darkest_level_stays_while_a_map_is_that_dark)
{
   Open open;
   table_of(open.view(), FieldPanel::kLevels).commit(0, kLitColumn, "80");
   press(open.view(), "Add level");
   size_t darkest = world_rules::kDefaultDarkness.size() + 1;
   CHECK_EQUAL(darkest, open.data().array(field_edits::kLevels)->size());

   enter_number(open.view(), "darkness", static_cast<int64_t>(darkest));
   press(open.view(), "Remove darkest");
   CHECK_EQUAL(darkest, open.data().array(field_edits::kLevels)->size());

   enter_number(open.view(), "darkness", 0);
   press(open.view(), "Remove darkest");
   CHECK_EQUAL(darkest - 1, open.data().array(field_edits::kLevels)->size());
   CHECK(!open.cave().contains("darkness"));
}

TEST(fade_rules_are_added_changed_and_removed)
{
   Open open;
   open.press_and_name("add map kind", "indoors");
   press(open.view(), FieldPanel::kAddFade);
   table_of(open.view(), FieldPanel::kFades).commit(0, 0, "indoors");
   table_of(open.view(), FieldPanel::kFades).commit(0, kFadeOutColumn, "black");
   CHECK(field_edits::fades(open.data()).front()->keys() == (std::vector<std::string>{"in", "from"}));

   press(open.view(), FieldPanel::kRemoveFade);
   CHECK(!open.data().contains(field_edits::kFades));
}

TEST(a_flight_point_is_added_and_moved)
{
   Open open;
   open.press_and_name(FieldPanel::kAddFlight, "camp");
   enter_number(open.view(), "x", 4);
   enter(open.view(), "Label", "Base camp");
   FlightPoint point = field_edits::flights(open.data()).front();
   CHECK_EQUAL("camp", point.name);
   CHECK_EQUAL("Base camp", point.label);
   CHECK_EQUAL("cave", point.map);
   CHECK(point.cell == (Cell{4, 0}));
}

TEST(a_field_action_follows_a_renamed_object_kind_when_the_world_is_saved)
{
   Open open;
   open.files.write("reference/project.json", kProject);
   open.files.write("battle.json", kBattle);
   open.files.write("structure.json", kStructure);
   list_of(open.view(), field_edits::kObjectKinds).select("bush");
   press(open.view(), "remove object kind");
   CHECK_EQUAL("Remove object kind: 'bush' is used by field action cut", open.host.asked().back());

   open.press_and_name("rename object kind", "shrub");
   CHECK(open.world().save_all() == std::vector<std::string>{"field action cut: bush -> shrub"});
}
