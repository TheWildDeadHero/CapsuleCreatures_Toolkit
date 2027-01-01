/// @file
/// Tests of the Override sets tab with its map tool, and of the problems shown under the map.
#include <algorithm>

#include "checks.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"
#include "world_edits/map_check.h"
#include "world_panels/overrides_panel.h"

using namespace jasper;

namespace
{

constexpr std::string_view kWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {},
   "maps": {"town": "town.json"}})";
constexpr std::string_view kMap = R"({"schema": "capsule.map/2", "id": "any", "tilesets": [], "metatiles": [],
   "layers": [{"bg": 3, "priority": 3, "purpose": "terrain"}], "chunks": [{"at": [1, 0], "cells": [], "layers": []}]})";

/// The Studio with a world of one map, its Override sets tab in front.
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
      show_tab(view(), WorldPage::kOverrides);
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

   void add(const std::string& name)
   {
      host.answer(name);
      press(view(), "Add...");
   }
};

} // namespace

TEST(an_override_set_is_made_painted_and_taken_back)
{
   Open open;
   open.add("gate");
   CHECK_EQUAL(override_edits::names(open.map()), std::vector<std::string>{"gate"});
   CHECK_EQUAL(table_of(open.view(), OverridesPanel::kCells).rows.front()[1].text, std::string("8,0"));

   show_tab(open.view(), WorldPage::kMap);
   open.session().select_extra(OverrideTool::kId);
   open.session().apply({{9, 0}, {10, 0}});
   CHECK_EQUAL(open.session().extra()->marks(open.session()).size(), 3u);
   CHECK(open.session().describe({9, 0}).find("override set gate: layer 0 -> None") != std::string::npos);

   show_tab(open.view(), WorldPage::kOverrides);
   table_of(open.view(), OverridesPanel::kCells).tick(0, 0, true);
   press(open.view(), "Take out");
   CHECK_EQUAL(table_of(open.view(), OverridesPanel::kCells).rows.size(), 2u);

   open.studio.page().undo();
   open.studio.page().undo();
   open.studio.page().undo();
   CHECK(override_edits::names(open.map()).empty());
   CHECK(list_of(open.view(), OverridesPanel::kSets).entries.empty());
}

TEST(a_set_that_lasts_needs_a_flag_of_the_scripts)
{
   Open open;
   open.add("gate");
   pick(open.view(), OverridesPanel::kLasting, "through a flag");
   CHECK(override_edits::persistence(*override_edits::sets(open.map()).front()).kind == override_edits::kUntilLeft);

   open.studio.world().world()->map("town").edit("By hand", [&]
   {
      override_edits::set_persistence(open.studio.world().world()->map("town").edit_data(), "gate",
                                      {override_edits::kFlag, "LEVER"});
   });
   std::vector<std::string> found = open.session().problems();
   CHECK(std::ranges::any_of(found, [](const std::string& line)
   {
      return line == "warning: override set 'gate' persists through flag 'LEVER', but the world names no scripts "
                     "manifest";
   }));
}

TEST(only_the_first_problems_of_a_map_are_shown)
{
   std::vector<std::string> many(7, "warning: odd");
   std::vector<std::string> shown = labels_of(MapCheck::view(many));
   CHECK_EQUAL(shown.size(), 5u);
   CHECK_EQUAL(shown.back(), std::string("... and 3 more"));
}
