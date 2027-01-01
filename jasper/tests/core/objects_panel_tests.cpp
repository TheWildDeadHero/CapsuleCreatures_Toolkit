/// @file
/// Tests of the Objects tab with its map tool, used as a person uses them.
#include <algorithm>

#include "checks.h"
#include "compilers/object_compiler.h"
#include "json/json_text.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "world_edits/object_edits.h"
#include "world_panels/objects_panel.h"

using namespace jasper;

namespace
{

constexpr std::string_view kWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {},
   "maps": {"town": "town.json"}})";
constexpr std::string_view kMap = R"({"schema": "capsule.map/2", "id": "any", "tilesets": [], "metatiles": [],
   "chunks": []})";
constexpr const char* kPlace = "Place a new object";
constexpr const char* kMove = "Move the chosen object here";
constexpr const char* kRemove = "Remove the objects here";

/// The Studio with a world of one map.
struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};

   Open()
   {
      files.write("world.json", kWorld);
      files.write("town.json", kMap);
      studio.open(files.world());
   }

   Node view() const
   {
      return studio.page().view();
   }

   MapSession& session() const
   {
      return *studio.world().session();
   }

   const json::Object& map() const
   {
      return studio.world().world()->map("town").data();
   }

   /// Clicks on the map with the Objects tool.
   void click(const std::string& action, Cell cell) const
   {
      show_tab(view(), WorldPage::kMap);
      session().select_extra(ObjectTool::kId);
      pick(session().extra()->settings([] {}), "Click", action);
      session().apply({cell});
   }

   void open_tab() const
   {
      show_tab(view(), WorldPage::kObjects);
   }

   /// A field of the first object, as the file has it.
   std::string field(const char* key) const
   {
      return json::format_flat(object_edits::find(map(), 0)->object.get(key));
   }
};

} // namespace

TEST(a_placed_object_becomes_a_spotter_and_is_marked)
{
   constexpr int kSight = 2;
   Open open;
   open.click(kPlace, {2, 3});
   open.open_tab();
   enter(open.view(), "Name", "guard");
   pick(open.view(), "Facing", "right");
   enter_number(open.view(), "Spotter sight (0: none)", kSight);
   CHECK_EQUAL(R"({"sight": 2})", open.field("spotter"));

   open.click(kMove, {4, 4});
   MapMarks marks = open.session().marked()->marks(open.session());
   CHECK_EQUAL(size_t{3}, marks.size());
   CHECK_EQUAL("S>", marks.at({4, 4}).text);
   CHECK_EQUAL("", marks.at({6, 4}).text);
   CHECK(open.session().describe({4, 4}).find("object 0 guard: sprite:NPC, static, facing right") != std::string::npos);

   open.open_tab();
   enter_number(open.view(), "Spotter sight (0: none)", 0);
   CHECK_EQUAL("null", open.field("spotter"));
}

TEST(removing_an_object_tells_whose_numbers_change)
{
   Open open;
   open.click(kPlace, {0, 0});
   open.click(kPlace, {1, 0});
   std::string told;
   open.studio.page().on_status = [&](const std::string& line) { told = line; };
   open.click(kRemove, {0, 0});
   CHECK(told.starts_with("The numbers of npc_2 went down by one"));
   CHECK_EQUAL("\"npc_2\"", open.field("name"));
}

TEST(a_route_is_checked_while_it_is_typed_and_stored_when_applied)
{
   Open open;
   open.click(kPlace, {0, 0});
   open.open_tab();
   pick(open.view(), "Movement", "custom");
   CHECK_EQUAL(R"({"steps": ["turn random", "wait 60"]})", open.field("route"));

   code_of(open.view(), ObjectsPanel::kRoute).commit("left 2\nfly");
   std::vector<std::string> labels = labels_of(open.view());
   CHECK(std::ranges::any_of(labels, [](const std::string& text) { return text.starts_with("step 2 (fly)"); }));
   CHECK_EQUAL(R"({"steps": ["turn random", "wait 60"]})", open.field("route"));

   code_of(open.view(), ObjectsPanel::kRoute).commit("left  2\n# a rest\nwait 30");
   tick(open.view(), "Repeat", false);
   press(open.view(), "apply route");
   CHECK_EQUAL(R"({"steps": ["left 2", "wait 30"], "repeat": false})", open.field("route"));
   CHECK(contains(code_of(open.view(), ObjectsPanel::kRoute).complete("face "), "toward"));
}

TEST(movement_settings_follow_the_movement)
{
   Open open;
   open.click(kPlace, {0, 0});
   open.open_tab();
   pick(open.view(), "Movement", "circuit");
   pick(open.view(), "Leg 1", "left");
   CHECK_EQUAL(R"({"legs": ["left", "up", "left", "right"]})", open.field("movement_args"));

   pick(open.view(), "Movement", "turn");
   CHECK_EQUAL("null", open.field("movement_args"));
   pick(open.view(), "Choose from", "2");
   tick(open.view(), "Turns to a running player in its sight", true);
   CHECK_EQUAL(R"({"choices": ["down", "up"], "watch_runner": true})", open.field("movement_args"));
   pick(open.view(), "Choose from", "4");
   CHECK_EQUAL(R"({"watch_runner": true})", open.field("movement_args"));
}

TEST(pages_replace_fields_while_their_conditions_hold)
{
   Open open;
   open.click(kPlace, {0, 0});
   open.open_tab();
   press(open.view(), ObjectsPanel::kAddPage);
   CHECK_EQUAL(R"([{"when": {"self": "A"}, "facing": "down"}])", open.field("pages"));

   tick(open.view(), "C", true);
   tick(open.view(), "Its own move route (movement custom)", true);
   pick(open.view(), "page Facing", "(the object's)");
   CHECK_EQUAL(R"([{"when": {"self": ["A", "C"]}, "route": {"steps": ["turn random", "wait 60"]}, )"
               R"("movement": "custom"}])", open.field("pages"));

   press(open.view(), ObjectsPanel::kAddPage);
   tick(open.view(), "Absent while this page applies", true);
   press(open.view(), "Up");
   CHECK(open.field("pages").starts_with(R"([{"when": {"self": "A"}, "hidden": true})"));

   press(open.view(), ObjectsPanel::kRemovePage);
   press(open.view(), ObjectsPanel::kRemovePage);
   CHECK_EQUAL("null", open.field("pages"));
}

TEST(an_object_view_allows_more_objects)
{
   constexpr int kNewSide = 3;
   Open open;
   open.open_tab();
   tick(open.view(), "Object view", true);

   for (int i = 0; i <= object_format::kMaxObjects; i++)
   {
      press(open.view(), "Add object");
   }

   tick(open.view(), "Object view", false);
   CHECK_EQUAL(size_t{1}, open.host.asked().size());
   CHECK(open.host.asked().back().find("the map lists 16 objects; without an object view at most 15") !=
         std::string::npos);
   enter_number(open.view(), "Left", kNewSide);
   CHECK_EQUAL("[3, 10, 7, 9]", json::format_flat(open.map().get(object_edits::kView)));
}
