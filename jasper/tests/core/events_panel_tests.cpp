/// @file
/// Tests of the Events tab with its map tool, and of the Interactions tab, used as a person uses them.
#include "checks.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "world_edits/event_edits.h"
#include "world_edits/interaction_edits.h"
#include "world_panels/events_panel.h"
#include "world_panels/interactions_panel.h"

using namespace jasper;

namespace
{

constexpr std::string_view kWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {},
   "maps": {"town": "town.json", "cave": "cave.json"}})";
constexpr std::string_view kMap = R"({"schema": "capsule.map/2", "id": "any", "tilesets": [], "metatiles": [],
   "chunks": []})";

/// The Studio with a world of two maps.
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
   }

   Node view() const
   {
      return studio.page().view();
   }

   MapSession& session() const
   {
      return *studio.world().session();
   }

   World& world() const
   {
      return *studio.world().world();
   }

   const json::Object& data() const
   {
      return world().file().data();
   }

   std::vector<json::Object> warps(const std::string& map) const
   {
      return event_edits::events(world().map(map).data(), EventKind::Warp);
   }

   void pick_in_tool(const std::string& label, const std::string& option) const
   {
      pick(session().extra()->settings([] {}), label, option);
   }

   /// The text of the mark on a cell, or a word for none.
   std::string mark(Cell cell) const
   {
      MapMarks marks = session().marked()->marks(session());
      return marks.contains(cell) ? marks.at(cell).text : "none";
   }

   void add_warp(const std::string& map, const json::Object& fields) const
   {
      Document& document = world().map(map);
      document.edit("Warp", [&]
      {
         int count = static_cast<int>(event_edits::events(document.data(), EventKind::Warp).size());
         event_edits::add(document.edit_data(), EventKind::Warp, {count, 0}, fields);
      });
   }
};

} // namespace

TEST(a_placed_warp_is_filled_in_moved_and_marked)
{
   Open open;
   open.session().select_extra(EventTool::kId);
   open.pick_in_tool("Event", "warp");
   open.session().apply({{2, 3}});

   show_tab(open.view(), WorldPage::kEvents);
   pick(open.view(), "To map", "cave");
   pick(open.view(), "Fires on", "door");
   pick(open.view(), "Direction", "up");
   CHECK_EQUAL(open.warps("town").front().text_or("direction", ""), "up");

   show_tab(open.view(), WorldPage::kMap);
   open.pick_in_tool("Click", "Move the chosen event here");
   open.session().apply({{4, 4}});
   CHECK_EQUAL(open.mark({4, 4}), "D");
   CHECK(open.session().describe({4, 4}).find("warp 0: warp to cave #0, door up") != std::string::npos);

   open.studio.page().undo();
   CHECK_EQUAL(open.mark({4, 4}), "none");
   CHECK_EQUAL(open.mark({2, 3}), "D");
}

TEST(a_step_warp_loses_its_direction)
{
   Open open;
   show_tab(open.view(), WorldPage::kEvents);
   press(open.view(), "Add warp");
   pick(open.view(), "Fires on", "press");
   CHECK_EQUAL(join(open.warps("town").front().keys(), " "), "at trigger direction");
   pick(open.view(), "Fires on", "step");
   CHECK_EQUAL(join(open.warps("town").front().keys(), " "), "at");
}

TEST(removing_a_warp_renumbers_unless_another_map_lands_there)
{
   Open open;
   open.add_warp("town", {{"to", "town"}, {"warp", 2}});
   open.add_warp("town", {{"to", "cave"}});
   open.add_warp("town", {{"to", "cave"}});
   open.add_warp("cave", {{"to", "town"}, {"warp", 2}});

   show_tab(open.view(), WorldPage::kEvents);
   table_of(open.view(), EventsPanel::kEvents).select(1);
   press(open.view(), EventsPanel::kRemove);
   CHECK_EQUAL(open.host.asked().size(), size_t{1});
   CHECK(open.host.asked().back().find("cave warp 0 land(s) on later warps of town") != std::string::npos);

   Document& cave = open.world().map("cave");
   cave.edit("Warp", [&] { event_edits::set(cave.edit_data(), EventKind::Warp, 0, {{"to", "dynamic"}}); });
   press(open.view(), EventsPanel::kRemove);
   CHECK_EQUAL(open.warps("town").size(), size_t{2});
   CHECK_EQUAL(open.warps("town").front().integer("warp", 0), int64_t{1});
}

TEST(a_step_hook_needs_a_power_of_two)
{
   Open open;
   show_tab(open.view(), WorldPage::kEvents);

   for (const char* period : {"12", "16"})
   {
      open.host.answer(std::string("counter"));
      open.host.answer(std::string(period));
      press(open.view(), EventsPanel::kAddHook);
   }

   std::vector<const json::Object*> hooks = event_edits::hooks(open.data());
   CHECK_EQUAL(hooks.size(), size_t{1});
   CHECK_EQUAL(event_edits::describe_hook(*hooks.front()), "counter: every 16 steps");
   press(open.view(), EventsPanel::kRemoveHook);
   CHECK(!open.data().contains("step_hooks"));
}

TEST(interaction_rules_are_added_moved_and_warned_about)
{
   Open open;
   show_tab(open.view(), WorldPage::kInteractions);
   enter(open.view(), "Script", " look ");
   press(open.view(), "Add");
   enter(open.view(), "Script", "stare");
   pick(open.view(), "Facing", "up");
   press(open.view(), "Add");

   json::Array rules = interaction_edits::rules(open.data());
   CHECK_EQUAL(rules.size(), size_t{2});
   CHECK_EQUAL(rules[1].object()->text_or("facing", ""), "up");

   // The second rule is chosen: moved first, it runs before the one that takes every direction.
   press(open.view(), "Up");
   CHECK_EQUAL(interaction_edits::rules(open.data())[0].object()->text_or("script", ""), "stare");
   press(open.view(), "Remove");
   CHECK_EQUAL(interaction_edits::rules(open.data()).size(), size_t{1});
}
