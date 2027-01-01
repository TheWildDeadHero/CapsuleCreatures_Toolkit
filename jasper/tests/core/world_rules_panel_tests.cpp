/// @file
/// Tests of the tabs of the world's own rules, used as a person uses them: levels, movement modes, behaviors, doors and
/// draw order.
#include "checks.h"
#include "compilers/movement_rules.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "world_edits/behavior_edits.h"
#include "world_edits/door_edits.h"
#include "world_edits/draw_order_edits.h"
#include "world_edits/level_edits.h"
#include "world_edits/mode_edits.h"
#include "world_panels/behaviors_panel.h"
#include "world_panels/levels_panel.h"
#include "world_panels/world_doors_panel.h"

using namespace jasper;

namespace
{

constexpr int kNameColumn = 1;
constexpr int kMeetsColumn = 2;
constexpr std::string_view kEmptyWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {}, "maps": {}})";

/// The Studio with an empty world.
struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};

   explicit Open(const char* tab)
   {
      files.write("world.json", kEmptyWorld);
      studio.open(files.world());
      show_tab(view(), tab);
   }

   Node view() const
   {
      return studio.page().view();
   }

   const json::Object& data() const
   {
      return studio.world().world()->file().data();
   }

   const json::Object& last_behavior() const
   {
      return *data().objects(behavior_edits::kKey).back();
   }

   void add(const std::string& name)
   {
      host.answer(name);
      press(view(), "Add...");
   }
};

} // namespace

TEST(the_first_change_writes_the_levels_out_and_the_default_takes_them_back)
{
   Open open(WorldPage::kLevels);
   CHECK(level_edits::are_default(open.data()));

   table_of(open.view(), LevelsPanel::kTable).commit(1, kMeetsColumn, "1, bridge");
   CHECK_EQUAL(open.data().array(level_edits::kKey)->size(), static_cast<size_t>(Elevation::kCount));

   table_of(open.view(), LevelsPanel::kTable).commit(Elevation::kCount - 1, kNameColumn, "deck");
   CHECK(open.data().objects(level_edits::kKey)[1]->get("meets") == json::Value(json::Array{1, "deck"}));

   press(open.view(), "Engine default");
   CHECK(level_edits::are_default(open.data()));
}

TEST(a_level_the_engine_refuses_is_told_and_changes_nothing)
{
   Open open(WorldPage::kLevels);
   table_of(open.view(), LevelsPanel::kTable).commit(1, kMeetsColumn, "nobody");
   CHECK_EQUAL(open.host.asked().size(), size_t{1});
   CHECK(level_edits::are_default(open.data()));
}

TEST(a_mode_is_added_and_behaviors_follow_its_name)
{
   Open open(WorldPage::kModes);
   open.add("bike");
   pick(open.view(), "Walk speed (pixels per frame)", "4");

   show_tab(open.view(), WorldPage::kBehaviors);
   open.add("mud");
   tick(open.view(), "Entered by every movement mode", false);
   list_of(open.view(), BehaviorsPanel::kPassable).tick("foot", false);
   CHECK(open.last_behavior().texts(mode_edits::kPassable) == std::vector<std::string>{"bike"});

   show_tab(open.view(), WorldPage::kModes);
   open.host.answer(std::string("cycle"));
   press(open.view(), "Rename...");
   CHECK(open.last_behavior().texts(mode_edits::kPassable) == std::vector<std::string>{"cycle"});
   CHECK_EQUAL(mode_edits::rows(open.data()).back().walk, 4);
}

TEST(a_ledge_keeps_one_kind_and_a_direction)
{
   Open open(WorldPage::kBehaviors);
   open.add("cliff");
   pick(open.view(), "Does", "ledge");
   pick(open.view(), "Direction", "left");
   CHECK(open.last_behavior().get("ledge").is("left"));

   pick(open.view(), "Does", "slide");
   CHECK(open.last_behavior().get("slide") == json::Value(true));
   CHECK(!open.last_behavior().contains("ledge"));
}

TEST(a_door_is_bound_to_a_metatile_and_changed)
{
   Open open(WorldPage::kDoors);
   enter(open.view(), "Metatile", "gate");
   enter(open.view(), "Door", "gate");
   press(open.view(), "Add");
   CHECK_EQUAL(open.host.asked().back(),
               "Add door binding: world door binding 0: door names a door asset (\"door:NAME\")");

   enter(open.view(), "Door", "door:gate");
   press(open.view(), "Add");
   enter(open.view(), "Metatile", "arch");
   press(open.view(), "Apply");
   CHECK(open.data().objects(door_edits::kKey).front()->get("metatile").is("arch"));

   press(open.view(), "Remove");
   CHECK(!open.data().contains(door_edits::kKey));
}

TEST(the_draw_order_keeps_only_what_differs_from_the_default)
{
   Open open(WorldPage::kDoors);
   enter_number(open.view(), "bias", 0);
   enter_number(open.view(), "base 3", 2);
   CHECK(open.data().child(draw_order_edits::kKey)->contains("bias"));
   CHECK(open.data().child(draw_order_edits::kKey)->contains(draw_order_edits::kBase));

   enter_number(open.view(), "bias", DrawOrder::missing("bias"));
   enter_number(open.view(), "base 3", 0);
   CHECK(!open.data().contains(draw_order_edits::kKey));
   CHECK(picture_of(open.view(), WorldDoorsPanel::kPreview).image != nullptr);
}
