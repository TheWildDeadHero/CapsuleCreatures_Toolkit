/// @file
/// Makes, opens and upgrades games as a person does, with a small engine that has one sample.
#include "checks.h"
#include "files.h"
#include "games/game_upgrade.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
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

constexpr std::string_view kSample = R"({
  "schema": "capsule.sample/1", "id": "sandbox_map", "name": "Meadow", "description": "A small sample.",
  "version": 1
})";

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host, ProgramFiles::in(JASPER_STUDIO_FOLDER)};
   std::string status;

   Open()
   {
      files.write("engine/src/script/script_vm.json", "{}");
      files.write("game/reference/project.json", kProject);
      studio.on_status = [this](const std::string& line) { status = line; };
   }

   void open_game()
   {
      studio.games().open(files.path("game/reference/project.json"));
   }

   std::vector<std::string> maps() const
   {
      return studio.world().world()->map_names();
   }

   bool was_asked(const std::string& part) const
   {
      return join(host.asked(), "\n").find(part) != std::string::npos;
   }
};

/// Fills in the form for a new folder.
SilentHost::Fill folder_form(const std::string& origin, const std::filesystem::path& folder)
{
   return [origin, folder](Panel& form)
   {
      list_of(form.view(), "origin").select(origin);
      enter(form.view(), "Folder", folder.string());
      enter(form.view(), "Name", "My quest");
   };
}

} // namespace

TEST(a_new_game_opens_on_the_map_its_world_starts_on)
{
   Open open;
   open.open_game();
   open.host.answer(folder_form("blank", open.files.path("quest")));
   open.studio.games().new_game();
   CHECK_EQUAL(open.studio.file()->string(), open.files.path("quest/reference/project.json").string());
   CHECK_EQUAL(open.studio.page().id(), "world");
   CHECK_EQUAL(open.studio.world().session()->map_name(), "start");
   CHECK(open.status.starts_with("New game: the world starts on the map start"));
   CHECK(json::load(*open.studio.file()).get("name").is("My_quest"));
}

TEST(a_new_game_is_asked_for_again_when_its_folder_is_in_use)
{
   Open open;
   open.host.answer(folder_form("blank", open.files.path("game")));
   open.host.answer([&](Panel& form) { enter(form.view(), "Folder", open.files.path("other").string()); });
   open.studio.games().new_game();
   CHECK(open.was_asked("New game"));
   CHECK_EQUAL(open.studio.file()->string(), open.files.path("other/reference/project.json").string());
   CHECK(json::load(*open.studio.file()).get("name").is("My_quest"));
}

TEST(a_sample_is_copied_into_a_game_of_its_own)
{
   Open open;
   open.open_game();
   open.host.answer([](Panel& form) { CHECK(list_of(form.view(), "origin").entries.empty()); });
   open.studio.games().open_sample();
   CHECK(open.was_asked("No sample projects found"));

   std::string app = "engine/apps/sandbox_map/";
   open.files.write(app + "sample.json", kSample);
   open.files.write(app + "reference/project.json",
                    R"({"schema": "capsule.project/1", "name": "sandbox", "maps": "data/world.json"})");

   for (const char* file : {"world.json", "ground.json", "extra.json", "field.json"})
   {
      open.files.write(app + "data/" + file, read_text_file(open.files.path(file)));
   }

   open.host.answer(folder_form("sandbox_map", open.files.path("mine")));
   open.studio.games().open_sample();
   CHECK_EQUAL(open.studio.file()->string(), open.files.path("mine/reference/project.json").string());
   CHECK_EQUAL(open.studio.world().session()->map_name(), "field");
   CHECK(open.status.starts_with("Open a sample: copied Meadow into "));
   CHECK(!is_there(open.files.path("mine/sample.json")));
}

TEST(what_replaces_the_open_game_asks_about_changes_first)
{
   Open open;
   int settled = 0;
   open.studio.games().on_settle = [&](const std::function<void()>&) { settled++; };
   open.open_game();
   open.studio.games().new_game();
   open.studio.games().open_sample();
   CHECK_EQUAL(settled, 3);
   CHECK(!open.studio.file());
}

TEST(the_world_page_offers_a_game_then_a_world)
{
   Open open;
   CHECK(contains(labels_of(open.studio.world().view()), "No game is open"));
   open.open_game();
   open.studio.show_page("world");
   CHECK(contains(labels_of(open.studio.page().view()), "This game has no world yet"));
   press(open.studio.page().view(), "Create a new world");
   CHECK_EQUAL(open.studio.page().id(), "world");
   CHECK(open.studio.world().world() != nullptr);
   CHECK(open.maps().empty());
   CHECK(open.status.starts_with("Create a new world: "));
   CHECK(json::load(*open.studio.file()).get("maps").is("data/world.json"));
}

TEST(a_world_outside_the_game_is_imported_and_then_named)
{
   Open open;
   open.open_game();
   open.host.answer(open.files.world().string());
   open.host.answer([](Panel& form)
   {
      CHECK_EQUAL(list_of(form.view(), "maps").entries.size(), 1u);
      CHECK(*list_of(form.view(), "maps").entries.front().ticked);
      CHECK(join(labels_of(form.view()), "\n").find("map field: imported") != std::string::npos);
   });
   open.studio.games().add_world();
   CHECK_EQUAL(join(open.maps(), " "), "field");
   CHECK(open.status.starts_with("Add world to game: "));
   CHECK(is_there(open.files.path("game/data/world.json")));

   // The world the game names already changes nothing.
   open.host.answer(open.files.path("game/data/world.json").string());
   open.studio.games().add_world();
   CHECK(open.status.starts_with("The game names this world already"));
}

TEST(another_world_in_the_game_replaces_the_named_one_when_agreed)
{
   Open open;
   open.open_game();
   press(open.studio.world().view(), "Create a new world");
   open.files.write("game/data/second.json", read_text_file(open.files.path("game/data/world.json")));
   open.host.answer(open.files.path("game/data/second.json").string());
   open.studio.games().add_world();
   CHECK(json::load(*open.studio.file()).get("maps").is("data/world.json"));
   open.host.answer(open.files.path("game/data/second.json").string());
   open.host.answer(SilentHost::Yes{});
   open.studio.games().add_world();
   CHECK(json::load(*open.studio.file()).get("maps").is("data/second.json"));
}

TEST(maps_are_imported_into_the_open_world_as_one_step)
{
   Open open;
   open.open_game();
   press(open.studio.world().view(), "Create a new world");
   WorldPage& page = open.studio.world();
   auto import = [&](SilentHost::Fill fill)
   {
      open.host.answer(open.files.world().string());
      open.host.answer(std::move(fill));
      page.menus().front().entries.front().click();
   };

   import([](Panel& form) { CHECK(contains(labels_of(form.view()), "Nothing ticked yet.")); });
   CHECK(open.maps().empty());

   for (const char* name : {"field", "field_2"})
   {
      import([](Panel& form) { list_of(form.view(), "maps").tick("field", true); });
      CHECK_EQUAL(open.maps().back(), name);
      CHECK_EQUAL(page.session()->map_name(), name);
   }

   CHECK(page.dirty());
   CHECK(!is_there(open.files.path("game/data/maps/field.json")));
   page.world()->file().undo();
   CHECK_EQUAL(join(open.maps(), " "), "field");
   open.studio.save_all();
   CHECK(!page.dirty());
   open.open_game();
   CHECK_EQUAL(join(open.maps(), " "), "field");
}

TEST(an_upgrade_keeps_the_originals_and_refuses_what_fails)
{
   Open open;
   std::vector<game_upgrade::Step> steps = {{"capsule.project", 1, "0.2", "names are written in capitals",
      [](json::Object& data, game_upgrade::StepContext& context)
   {
      data.set("schema", "capsule.project/2");
      data.set("name", "TINY");
      context.notes.emplace_back("check the name");
   }}};

   std::filesystem::path project = open.files.path("game/reference/project.json");
   game_upgrade::Plan plan = game_upgrade::plan(project, steps);
   CHECK_EQUAL(plan.files.size(), 1u);
   CHECK(plan.refused.empty());
   CHECK(game_upgrade::describe(plan).find("names are written in capitals") != std::string::npos);
   std::filesystem::path originals = game_upgrade::apply(plan).value();
   CHECK(json::load(project).get("schema").is("capsule.project/2"));
   CHECK(json::load(project).get("name").is("TINY"));
   CHECK_EQUAL(read_text_file(originals / "reference/project.json"), std::string(kProject));
   CHECK(game_upgrade::plan(project, steps).files.empty());

   // A step that leaves the version as it was.
   steps.push_back({"capsule.project", 2, "0.3", "nothing", [](json::Object&, game_upgrade::StepContext&) {}});
   CHECK_EQUAL(game_upgrade::plan(project, steps).refused.size(), 1u);
}

TEST(new_battle_data_is_made_of_the_ticked_parts)
{
   Open open;
   open.open_game();
   std::filesystem::path made;
   open.host.answer([&](Panel& form)
   {
      list_of(form.view(), "templates").select("blank");
      tick(form.view(), "Logic", false);
      enter(form.view(), "Folder", open.files.path("battle").string());
   });
   open.studio.games().new_battle([&](const std::filesystem::path& path) { made = path; });
   CHECK_EQUAL(made.string(), open.files.path("battle/battle.json").string());
   CHECK(std::filesystem::exists(made));
   CHECK(std::filesystem::exists(open.files.path("battle/structure.json")));
   CHECK(!std::filesystem::exists(open.files.path("battle/ruleset.json")));
}
