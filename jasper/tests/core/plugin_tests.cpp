/// @file
/// A game with the engine's sample plugin and one of the tests' own, in the whole window. The plugins are Python code,
/// so most of these tests need Python and the engine; JASPER_TEST_ENGINE names its folder, and without it they pass
/// without looking.
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <thread>

#include "checks.h"
#include "collections.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "pages/project_page.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "plugin_panels/plugin_data_panel.h"
#include "plugin_panels/plugins_panel.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;

namespace
{

constexpr const char* kEngineVariable = "JASPER_TEST_ENGINE";
constexpr const char* kSample = "samples/plugins/party_moods";
constexpr const char* kParty = "Novice Kit";
constexpr const char* kRival = "Scholar Wen";

constexpr std::string_view kToolsManifest = R"({
  "schema": "capsule.plugin/1", "id": "sample.tools", "version": "2026.01.01.0000", "api": 4,
  "title": "Tools", "extension": {"module": "tools_plugin"}
}
)";

constexpr std::string_view kToolsCode = R"py(
import json

from capsule_studio.plugins.native import NativePanel, heading
from capsule_studio.plugins.registry import BestiaryImporter, Diagnostic


def rename(args):
   data = json.load(open(args.project))
   data["name"] = args.name + ("!" if args.loud else "") * args.times
   json.dump(data, open(args.project, "w"))
   print("renamed to " + data["name"])


def arguments(parser):
   parser.add_argument("name", help="the new name")
   parser.add_argument("--loud", action="store_true")
   parser.add_argument("--times", type=int, default=1)


def follow(change):
   world = change.open(change.project_path.parent.parent / "data/world.json", "capsule.world/1")
   if change.new is not None:
      with world.edit(change.label):
         world.data["ext"] = {"sample.tools": change.new}
   return ["the world's " + change.old]


class Counts(BestiaryImporter):
   id = "counts"
   title = "Counts from a file..."
   description = "one number"
   file_filter = "Count files (*.count);;All files (*)"

   def run(self, bestiary, data, source, options):
      data["ext"] = {"sample.tools": {"count": int(source.read_text())}}
      return ["counted " + source.name]


class Page(NativePanel):
   def form(self):
      return heading("title", "a page of Tools")


def register(ctx):
   ctx.add_rename_hook(follow)
   ctx.add_validator(lambda world, name: [Diagnostic("warning", name + " is dull", map=name)])
   ctx.add_bestiary_validator(lambda found: [Diagnostic("info", found.path.name + " is short")])
   ctx.add_bestiary_importer(Counts())
   ctx.add_bestiary_tab("counts", "Counting", Page)
   ctx.add_native_panel("on_world", "World tool", Page)
   ctx.add_native_panel("on_battle", "Battle tool", Page, hosts=("battle-editor", "scene-editor"))
   ctx.add_command("rename", "gives the game a name", arguments, rename)
)py";

/// The engine the tests may use, or an empty path.
std::filesystem::path engine()
{
   const char* named = std::getenv(kEngineVariable);

   if (named == nullptr)
   {
      std::printf("%s is not set: a test with plugins is left out\n", kEngineVariable);
   }

   return named != nullptr ? std::filesystem::path(named) : std::filesystem::path();
}

ProgramFiles program()
{
   ProgramFiles found = ProgramFiles::in(JASPER_STUDIO_FOLDER);
   found.engine = engine();
   return found;
}

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio;
   std::vector<std::string> said;

   explicit Open(const ProgramFiles& program) : studio(&host, program)
   {
      studio.on_status = [this](const std::string& line) { said.push_back(line); };
   }

   /// A new game that lists some plugins, with the Project page in front.
   void open_game(const ProgramFiles& program, const std::vector<std::string>& plugins)
   {
      host.answer([this](Panel& form)
      {
         list_of(form.view(), "origin").select("starter");
         enter(form.view(), "Folder", files.path("game").string());
         enter(form.view(), "Name", "Moody");
      });
      studio.games().new_game();

      std::filesystem::path sample = program.engine / kSample;

      for (const auto& entry : std::filesystem::recursive_directory_iterator(sample))
      {
         if (entry.is_regular_file())
         {
            files.write("game/moods/" + relative_path(entry.path(), sample), read_text_file(entry.path()));
         }
      }

      files.write("game/tools/plugin.json", kToolsManifest);
      files.write("game/tools/tools_plugin/__init__.py", kToolsCode);
      json::Object project = json::load(project_file());
      project.set("plugins", json::Array::of(plugins));
      files.write("game/reference/project.json", json::format(project));
      studio.games().open(project_file());
      studio.show_page("project");
   }

   std::filesystem::path project_file() const
   {
      return files.path("game/reference/project.json");
   }

   Node view()
   {
      return studio.page().view();
   }

   std::string text()
   {
      return join(labels_of(view()), "\n");
   }

   bool shows(const std::string& part)
   {
      return text().find(part) != std::string::npos;
   }

   /// A document of the game that the plugins' data or a page opened.
   Document& document(const std::string& file)
   {
      return *studio.plugins().open.workspace().find(files.path(file));
   }

   /// A party's block of the sample plugin as JSON text; empty without one.
   std::string block(const std::string& party)
   {
      for (const json::Object* entry : document("game/data/battle.json").data().objects("parties"))
      {
         const json::Object* blocks = entry->child("ext");

         if (entry->text_or("name", "") == party && blocks != nullptr)
         {
            const json::Value* found = blocks->find("sample.party_moods");
            return found != nullptr ? json::format_flat(*found) : "";
         }
      }

      return "";
   }

   /// Undoes as the window's menu does.
   void undo()
   {
      studio.page().undo();
   }
};

/// Runs a test with an open game, when there is an engine.
void with_game(const std::vector<std::string>& plugins, const std::function<void(Open&)>& test)
{
   if (ProgramFiles files = program(); !files.engine.empty())
   {
      Open open(files);
      open.open_game(files, plugins);
      test(open);
   }
}

} // namespace

TEST(a_plugins_block_is_added_edited_and_undone)
{
   with_game({"moods"}, [](Open& open)
   {
      open.studio.page().bring_front(ProjectPage::kPluginData);
      CHECK_EQUAL(list_of(open.view(), PluginDataPanel::kRecords).selected, kParty);
      CHECK(open.shows("has no block yet"));
      press(open.view(), "Add block");
      CHECK_EQUAL(*open.studio.page().undo_label(), "Set Party moods (sample plugin) on party Novice Kit");
      pick(open.view(), "mood", "angry");
      enter_number(open.view(), "bonus", 3);
      CHECK_EQUAL(open.block(kParty), R"({"mood": "angry", "bonus": 3})");
      CHECK(open.shows("No problems"));
      CHECK(open.shows("Novice Kit fights angry.\nThe AI adds 3"));

      enter(open.view(), "Rival", kParty);
      open.view();
      CHECK(open.shows("an opponent cannot be its own rival"));
      open.undo();
      press(open.view(), "Remove block");
      CHECK_EQUAL(open.block(kParty), "");

      constexpr int kSteps = 4;

      for (int i = 0; i < kSteps; i++)
      {
         open.undo();
      }

      CHECK_EQUAL(open.block(kParty), "");
      CHECK(!open.document("game/data/battle.json").undo_label());
   });
}

TEST(a_cell_with_a_plugins_block_is_chosen_by_its_place)
{
   with_game({"moods"}, [](Open& open)
   {
      open.studio.page().bring_front(ProjectPage::kPluginData);
      pick(open.view(), "Attach point", "cell");
      enter_number(open.view(), "x", 2);
      enter_number(open.view(), "y", -1);
      press(open.view(), "Go");
      std::string cell = list_of(open.view(), PluginDataPanel::kRecords).selected;
      CHECK(cell.ends_with("@2,-1"));
      press(open.view(), "Add block");
      open.view();
      std::vector<ListEntry> entries = list_of(open.view(), PluginDataPanel::kRecords).entries;
      CHECK(std::ranges::any_of(entries, [&](const ListEntry& entry)
      {
         return entry.text == cell && !entry.detail.empty();
      }));
      CHECK(open.shows("Standing at " + cell + " feels calm."));
   });
}

TEST(a_plugins_file_is_exported_and_imported_as_one_step)
{
   with_game({"moods"}, [](Open& open)
   {
      std::string file = open.files.path("moods.csv").string();
      open.studio.page().bring_front(ProjectPage::kPluginData);
      open.host.answer(file);
      press(open.view(), "Export...");
      CHECK_EQUAL(open.said.back(), "Exported moods.csv");
      std::string text = read_text_file(file);
      CHECK(text.starts_with("party,mood,bonus,rival\nNovice Kit,,,\n"));

      open.files.write("moods.csv", replaced(replaced(text, "Kit,,,", "Kit,angry,5,"),
                                             "Wen,,,", "Wen,calm,,Novice Kit"));
      open.host.answer(file);
      press(open.view(), "Import...");
      CHECK_EQUAL(open.said.back(), "Imported moods.csv: 2 record(s) changed");
      CHECK_EQUAL(open.block(kParty), R"({"mood": "angry", "bonus": 5})");
      open.undo();
      CHECK_EQUAL(open.block(kParty), "");

      open.files.write("moods.csv", replaced(text, "Kit,,,", "Kit,furious,5,"));
      open.host.answer(file);
      press(open.view(), "Import...");
      CHECK(open.host.asked().back().find("one of calm, angry, cheerful is needed, not 'furious'") !=
            std::string::npos);
   });
}

TEST(a_plugins_command_runs_and_its_changes_are_shown)
{
   with_game({"moods", "tools"}, [](Open& open)
   {
      open.studio.page().bring_front(ProjectPage::kPlugins);
      list_of(open.view(), PluginsPanel::kList).select(open.files.path("game/tools").string());
      open.host.answer([](Panel& form)
      {
         enter(form.view(), "name", "Brave New");
         tick(form.view(), "--loud", true);
         enter(form.view(), "times", "2");
      });
      press(open.view(), "rename...");

      constexpr std::chrono::seconds kPatience{30};
      constexpr std::chrono::milliseconds kPause{20};
      auto end = std::chrono::steady_clock::now() + kPatience;
      std::string last = "sample.tools rename changed 1 file(s); the game was opened again";

      while (!contains(open.said, last) && std::chrono::steady_clock::now() < end)
      {
         open.host.run_waiting();
         std::this_thread::sleep_for(kPause);
      }

      CHECK(contains(open.said, last));
      CHECK(code_of(open.view(), PluginPrograms::kOutput).text.find("renamed to Brave New!!") != std::string::npos);
      CHECK_EQUAL(open.document("game/reference/project.json").data().text_or("name", ""), "Brave New!!");
      CHECK_EQUAL(open.studio.page().front_tab(), ProjectPage::kPlugins);
   });
}

TEST(a_rename_is_followed_into_a_plugins_blocks_and_by_its_code)
{
   with_game({"moods", "tools"}, [](Open& open)
   {
      Document& battle = open.document("game/data/battle.json");
      battle.edit("set", [&]
      {
         json::Object& party = *battle.edit_data().edit_array("parties")->edit(0).edit_object();
         party.set("ext", json::parse(R"({"sample.party_moods": {"rival": "Scholar Wen"}})"));
      });
      std::vector<std::string> places =
         open.studio.plugins().open.follow_battle_rename("parties", kRival, "Sage", "Rename");
      CHECK_EQUAL(join(places, "\n"),
                  "sample.party_moods party Novice Kit: rival\nsample.tools: the world's Scholar Wen");
      CHECK_EQUAL(open.block(kParty), R"({"rival": "Sage"})");
      Document& world = open.document("game/data/world.json");
      CHECK_EQUAL(world.data().child("ext")->text_or("sample.tools", ""), "Sage");
      battle.undo();
      CHECK(!world.data().contains("ext"));
   });
}

TEST(plugins_add_tabs_and_checks_to_the_other_pages)
{
   with_game({"moods", "tools"}, [](Open& open)
   {
      std::string notes = join(open.studio.world().session()->problems(), "\n");
      CHECK(notes.find(" is dull") != std::string::npos);

      for (const char* page : {"world", "assets", "battle"})
      {
         open.studio.show_page(page);
         std::string tab = page == std::string("world") ? "plugin/on_world" : "plugin/on_battle";
         open.studio.page().bring_front(tab);
         CHECK_EQUAL(open.studio.page().front_tab(), tab);
         CHECK(open.shows("belongs to the plugin Tools"));
         CHECK(!open.studio.page().undo_label());
      }

      open.studio.plugins().open.close();
      open.view();
      CHECK_EQUAL(open.studio.page().front_tab(), "species");
   });
}

TEST(a_plugin_fills_and_checks_the_bestiary)
{
   with_game({"tools"}, [](Open& open)
   {
      open.studio.show_page("world");
      open.studio.page().bring_front("bestiary");

      if (!open.shows("is short"))
      {
         press(open.view(), "New bestiary...");
      }

      open.view();
      CHECK(open.shows("is short [sample.tools]"));
      open.files.write("some.count", "12");
      open.host.answer(open.files.path("some.count").string());
      press(open.view(), "Counts from a file...");
      CHECK_EQUAL(open.said.back(), "counted some.count");
      CHECK_EQUAL(*open.studio.page().undo_label(), "Counts from a file...");
      Document& bestiary = open.document("game/data/bestiary.json");
      CHECK_EQUAL(json::format_flat(bestiary.data().get("ext")), R"({"sample.tools": {"count": 12}})");
      open.undo();
      CHECK(!bestiary.data().contains("ext"));
      show_tab(open.view(), "plugin/sample.tools/Counting");
      CHECK(open.shows("belongs to the plugin sample.tools"));
   });
}

TEST(plugins_that_cannot_be_used_say_why)
{
   Open open(ProgramFiles::in(JASPER_STUDIO_FOLDER));
   open.files.write("game/a/plugin.json", R"({
     "schema": "capsule.plugin/1", "id": "sample.a", "version": "2026.01.01.0000", "api": 3,
     "requires": {"plugins": ["sample.b"]}, "extension": {"module": "a"}
   })");
   open.files.write("game/reference/project.json", R"({"schema": "capsule.project/1", "plugins": ["a", "gone"]})");
   open.studio.games().open(open.project_file());
   open.studio.show_page("project");
   open.studio.page().bring_front(ProjectPage::kPluginData);
   CHECK(open.studio.page().front_tab() != ProjectPage::kPluginData);
   open.studio.page().bring_front(ProjectPage::kPlugins);
   CHECK(open.shows("plugin sample.a: needs plugin(s) sample.b (list them first)"));
   list_of(open.view(), PluginsPanel::kList).select(open.files.path("game/gone").string());
   CHECK(open.shows("cannot read"));
}
