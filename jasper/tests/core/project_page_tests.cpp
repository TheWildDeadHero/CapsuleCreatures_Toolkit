/// @file
/// Uses the Project page as a person does, on a small game with a small engine and a build folder beside it.
#include "checks.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_page.h"
#include "panels/silent_host.h"
#include "project/build_usage.h"
#include "project_panels/build_memory_panel.h"
#include "project_panels/build_usage_panel.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;

namespace
{

constexpr std::string_view kProject = R"({
  "schema": "capsule.project/1",
  "name": "tiny"
}
)";

constexpr std::string_view kCache = R"(# This is the CMakeCache file.
//The assembler
CAPSULE_GBAFIX:FILEPATH=/opt/gbafix
CAPSULE_GBA_STACK_RESERVE:STRING=1024
)";

constexpr std::string_view kReport = R"({
  "schema": "capsule.usage-report/1", "game": "tiny",
  "used": {"script.op": {"Goto": 3}, "effect.op": {"KeepItem": 1}},
  "modules": {"seq": {"used": false, "by": []}, "growth": {"used": true, "by": ["battle.feature"]},
              "storage": {"used": false, "by": []}, "core": {"used": true, "by": ["base"]}}
})";

constexpr std::string_view kSuggestion = R"({
  "schema": "capsule.exclude/1", "game": "tiny", "generated_from": "usage/tiny.json",
  "modules": [{"name": "seq", "reason": "no compiler records it"}],
  "script_ops": [{"name": "Call", "reason": "no script emits it"}]
})";

constexpr std::string_view kMachine = R"({"ops": [
  {"id": 2, "name": "Call", "kind": "generic"}, {"id": 1, "name": "Goto", "kind": "generic"},
  {"id": 3, "name": "Battle", "kind": "game"}
]})";

constexpr std::string_view kListing = R"(08000000 00000010 T _ZN7capsule3seq4playEv
08000010 00000008 T _ZN7capsule5clock3nowEv
08000018 00000100 T main
03000000 a __absolute
)";

constexpr std::string_view kEffects = R"(enum class Op : uint8_t
{
   End,
   KeepItem,   // leaves the item
   ShowText,
};

enum class Hook : uint8_t
{
   TurnEnd = 1,
   AfterHit,
};
)";

const std::string kBuildFile = "game/build/gba/";

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   UserSettings settings;
   ProjectPage page{settings, {}};
   std::string status;

   Open()
   {
      files.write("engine/src/script/script_vm.json", kMachine);
      files.write("engine/include/capsule/battle/effect.h", kEffects);
      files.write("engine/src/seq/seq.cpp", "");
      files.write("engine/src/core/clock.cpp", "");
      files.write("engine/assets/text/ascii.codepage.json", "{}");
      files.write("game/reference/project.json", kProject);
      files.write(kBuildFile + "CMakeCache.txt", kCache);
      files.write(kBuildFile + "usage/tiny.json", kReport);
      files.write(kBuildFile + "usage/tiny.exclude.json", kSuggestion);
      files.write(kBuildFile + "usage/tiny.exclude-check.txt", "warning: module x: gone\nexclude_check: 0 errors\n");
      files.write(kBuildFile + "capsule_tiny.nm", kListing);
      page.set_host(&host);
      page.on_status = [this](const std::string& line) { status = line; };
      page.open(files.path("game/reference/project.json"));
   }

   std::string built(const std::string& name) const
   {
      return read_text_file(files.path(kBuildFile + name));
   }

   json::Value setting(const std::string& key) const
   {
      const json::Object* build = page.project()->data().child("build");
      return build != nullptr ? build->get(key) : json::Value();
   }

   bool shows(const std::string& part)
   {
      return join(labels_of(page.view()), "\n").find(part) != std::string::npos;
   }
};

/// A row of a table as text; check boxes show as [x], [ ] and, when they cannot change, (x) and ( ).
std::string row_text(const TableNode& table, size_t row)
{
   std::vector<std::string> cells;

   for (const TableNode::Cell& cell : table.rows.at(row))
   {
      std::string box = cell.is_fixed ? "( )" : "[ ]";
      box[1] = cell.ticked.value_or(false) ? 'x' : ' ';
      cells.push_back(cell.ticked ? box : cell.text);
   }

   return join(cells, "|");
}

} // namespace

TEST(a_build_setting_is_set_checked_and_reset)
{
   Open open;
   tick(open.page.view(), "use vram_must_land_slots", true);
   CHECK(open.setting("vram_must_land_slots") == json::Value(32));
   pick(open.page.view(), "vram_must_land_slots", "64");
   CHECK(open.setting("vram_must_land_slots") == json::Value(64));
   CHECK_EQUAL(open.page.undo_label().value_or(""), "Set vram_must_land_slots");
   tick(open.page.view(), "use vram_must_land_slots", false);
   CHECK(!open.page.project()->data().contains("build"));
   tick(open.page.view(), "use vram_must_land_slots", true);
   CHECK(open.setting("vram_must_land_slots") == json::Value(64));
}

TEST(wait_states_are_changed_by_field_and_as_a_number)
{
   Open open;
   tick(open.page.view(), "use gba_waitcnt", true);
   CHECK(open.setting("gba_waitcnt").is("0x4014"));
   pick(open.page.view(), "prefetch", "off");
   CHECK(open.setting("gba_waitcnt").is("0x0014"));
   CHECK(open.shows("prefetch buffer is off"));
   enter(open.page.view(), "gba_waitcnt", "0x2000");
   CHECK(open.setting("gba_waitcnt").is("0x0014"));
   CHECK_EQUAL(open.host.asked().size(), 1u);
   enter(open.page.view(), "gba_waitcnt", "0x4014");
   CHECK(!open.shows("prefetch buffer is off"));
}

TEST(the_link_settings_of_a_build_folder_are_changed_in_its_cache)
{
   Open open;
   open.page.show_tab(ProjectPage::kMemory);
   tick(open.page.view(), BuildMemoryPanel::kChecks, false);
   enter_number(open.page.view(), BuildMemoryPanel::kReserve, 512);
   tick(open.page.view(), BuildMemoryPanel::kHasArena, true);
   enter_number(open.page.view(), BuildMemoryPanel::kArena, 4096);
   CHECK_EQUAL(open.built("CMakeCache.txt"), "# This is the CMakeCache file.\n//The assembler\n"
               "CAPSULE_GBAFIX:FILEPATH=/opt/gbafix\nCAPSULE_GBA_STACK_RESERVE:STRING=512\n"
               "CAPSULE_GBA_MEMORY_CHECKS:BOOL=OFF\nCAPSULE_SCREEN_ARENA_BYTES:STRING=4096\n");
   CHECK(open.shows("overrides it"));
   enter_number(open.page.view(), BuildMemoryPanel::kArena, 4097);
   CHECK_EQUAL(open.host.asked().size(), 1u);
}

TEST(a_build_log_shows_the_memory_of_its_programs)
{
   Open open;
   open.files.write("build.log",
                    "GBA memory (tiny): EWRAM 65536 of 262144 B (196608 B free); IWRAM code + data 31000 of 32768 B, "
                    "stack 1500 B (reserve 2048 B) - DOES NOT FIT\n"
                    "ld: GBA memory: IWRAM leaves too little stack.\n");
   open.page.show_tab(ProjectPage::kMemory);
   open.host.answer(open.files.path("build.log").string());
   press(open.page.view(), "Open build log...");
   TableNode table = table_of(open.page.view(), BuildMemoryPanel::kPrograms);
   CHECK_EQUAL(row_text(table, 0), "tiny|65536 of 262144|196608|31000 of 32768|1500|2048|NO");
   CHECK(open.shows("link failed: GBA memory: IWRAM leaves too little stack"));
   CHECK(open.shows("is 50% of the 65536 B"));
}

TEST(what_the_last_build_does_not_use_can_be_excluded)
{
   Open open;
   open.page.show_tab(ProjectPage::kUsage);
   TableNode modules = table_of(open.page.view(), BuildUsagePanel::kModules);
   CHECK_EQUAL(row_text(modules, 0), "core|base||8|");
   CHECK_EQUAL(row_text(modules, 1), "growth|battle.feature||0|( )");
   CHECK_EQUAL(row_text(modules, 2), "seq|||16|[ ]");
   CHECK_EQUAL(row_text(modules, 3), "storage||yes|0|( )");
   TableNode operations = table_of(open.page.view(), BuildUsagePanel::kOperations);
   CHECK_EQUAL(row_text(operations, 0), "Goto|3|( )");
   CHECK_EQUAL(row_text(operations, 1), "Call||[ ]");
   CHECK(open.shows("warning: module x: gone"));

   press(open.page.view(), "Exclude all suggested");
   table_of(open.page.view(), BuildUsagePanel::kEffects).tick(2, 4, true);
   press(open.page.view(), "Save");
   CHECK_EQUAL(open.status, "Wrote exclude.json: 1 modules, 1 script ops, 1 effect items excluded; the project now "
                            "names it (save the project) - the next build checks it");
   json::Object manifest = json::load(open.files.path("game/reference/exclude.json"));
   CHECK_EQUAL(manifest.objects("effect_ops").front()->text_or("reason", ""), "chosen in the studio");
   CHECK_EQUAL(manifest.objects("modules").front()->text_or("reason", ""), "no compiler records it");
   CHECK(open.page.project()->data().get("exclude").is("reference/exclude.json"));
   CHECK(open.page.dirty());
}

TEST(effect_items_are_filtered_and_ordered)
{
   Open open;
   open.page.show_tab(ProjectPage::kUsage);
   auto items = [&] { return table_of(open.page.view(), BuildUsagePanel::kEffects); };
   CHECK_EQUAL(items().rows.size(), 4u);
   CHECK_EQUAL(row_text(items(), 0), "End|op|0|core|[ ]");
   CHECK_EQUAL(row_text(items(), 1), "KeepItem|op|1||( )");
   CHECK_EQUAL(row_text(items(), 3), "after_hit|hook|0||[ ]");

   pick(open.page.view(), BuildUsagePanel::kEffectOrder, "Most used first");
   CHECK_EQUAL(items().rows.front().front().text, "KeepItem");
   pick(open.page.view(), BuildUsagePanel::kEffectKind, "hook");
   CHECK_EQUAL(items().rows.size(), 1u);
   CHECK(open.shows("1 of 4"));
   items().tick(0, 4, true);
   pick(open.page.view(), BuildUsagePanel::kEffectKind, "All kinds");
   enter(open.page.view(), BuildUsagePanel::kEffectName, "HIT");
   CHECK_EQUAL(row_text(items(), 0), "after_hit|hook|0||[x]");

   // What is excluded is what the manifest says, so that a row stays while its box is changed.
   pick(open.page.view(), BuildUsagePanel::kEffectState, "Excluded");
   CHECK(items().rows.empty());
   press(open.page.view(), "Save");
   CHECK_EQUAL(row_text(items(), 0), "after_hit|hook|0||[x]");
}

TEST(a_game_can_be_allowed_every_effect_item_again)
{
   tests::TestWorld files;
   files.write("game/reference/project.json", R"({"name": "tiny", "exclude": "reference/exclude.json"})");
   files.write("game/reference/exclude.json", R"({"schema": "capsule.exclude/1", "modules": [{"name": "seq"}],
                                                 "effect_ops": [{"name": "End"}], "effect_hooks": []})");
   build_usage::keep_effect_items(files.path("game/reference/project.json"), files.path("game"));
   json::Object manifest = json::load(files.path("game/reference/exclude.json"));
   CHECK_EQUAL(manifest.objects("modules").size(), 1u);
   CHECK(manifest.array("effect_ops")->empty());
}

TEST(the_build_folder_is_remembered_for_the_game)
{
   Open open;
   std::filesystem::path folder = open.files.path("elsewhere");
   open.page.show_tab(ProjectPage::kMemory);
   enter(open.page.view(), BuildMemoryPanel::kFolder, folder.string());
   CHECK(open.shows("no CMakeCache.txt"));
   open.page.open(open.files.path("game/reference/project.json"));
   open.page.show_tab(ProjectPage::kUsage);
   CHECK(open.shows("elsewhere"));
}
