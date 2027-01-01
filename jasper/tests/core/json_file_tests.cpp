/// @file
/// Looks at JSON files as trees, and records the program's performance.
#include <thread>

#include "checks.h"
#include "errors.h"
#include "files.h"
#include "games/json_file.h"
#include "pages/json_file_panel.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;

TEST(a_json_file_says_what_it_is_and_holds)
{
   tests::TestWorld files;
   files.write("story.json", R"({"scenes": [1, 2], "title": "Ä"})");
   JsonFile story = JsonFile::open(files.path("story.json"));
   CHECK_EQUAL(story.banner(), "story.json (33 bytes, no schema): read-only here; no studio editor: importer / game "
                               "data, shown read-only");
   auto inside = JsonPart(story.data).inside();
   CHECK_EQUAL(inside.front().first, "scenes");
   CHECK_EQUAL(inside.front().second.summary(), "[2 items]");
   CHECK_EQUAL(inside.back().second.summary(), "\"Ä\"");
   CHECK(!inside.back().second.opens());
   CHECK(JsonFile::open(files.world()).banner().ends_with("a studio editor opens it for editing"));
   CHECK(JsonFile::is_other(files.world(), "capsule.assets/1"));

   files.write("broken.json", "{");
   CHECK(tests::throws<DocumentError>([&] { JsonFile::open(files.path("broken.json")); }));
   CHECK(!JsonFile::is_other(files.path("broken.json"), "capsule.assets/1"));
}

TEST(a_long_list_is_split_into_groups)
{
   constexpr size_t kItems = 401;
   auto groups = JsonPart(json::Value(json::Array::repeat(json::Value(0), kItems))).inside();
   CHECK_EQUAL(groups.back().first, "[400-400]");
   CHECK_EQUAL(groups.back().second.summary(), "(1 of 401)");
   CHECK_EQUAL(groups[1].second.inside().front().first, "[200]");
}

TEST(the_data_view_opens_and_closes_what_is_chosen)
{
   tests::TestWorld files;
   files.write("story.json", R"({"scenes": [1, [2]]})");
   SilentHost host;
   std::optional<JsonFile> shown;
   Studio studio(&host);
   studio.games().on_show_data = [&](JsonFile file) { shown = std::move(file); };
   host.answer(files.path("story.json").string());
   studio.games().view_data_file();
   CHECK(shown.has_value());

   JsonFilePanel panel(*shown);
   list_of(panel.view(), JsonFilePanel::kValues).select("/0");
   list_of(panel.view(), JsonFilePanel::kValues).select("/0/1");
   ListEntry scenes = list_of(panel.view(), JsonFilePanel::kValues).entries.front();
   CHECK_EQUAL(scenes.entries.back().entries.front().detail, "2");
   list_of(panel.view(), JsonFilePanel::kValues).select("/0");
   CHECK(list_of(panel.view(), JsonFilePanel::kValues).entries.front().entries.empty());
}

TEST(a_performance_report_names_pages_and_stalls)
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio(&host, {}, files.path("settings.json"));
   Recorder& recorder = studio.recorder();
   studio.help_menu().entries.front().click();
   CHECK(studio.help_menu().entries.front().is_ticked);
   recorder.note("world", Recorder::Milliseconds(2), Recorder::Milliseconds(3));

   constexpr std::chrono::milliseconds kStall{80};
   std::this_thread::sleep_for(kStall);
   host.run_waiting();
   studio.help_menu().entries.front().click();
   CHECK(!recorder.is_recording());

   std::string told = host.asked().back();
   size_t place = told.find("profiles/studio-");
   CHECK(place != std::string::npos);
   std::string report = read_text_file(files.path(trimmed(told.substr(place))));
   CHECK(report.find("after world was shown") != std::string::npos);
   CHECK(report.find("studio: page in front world; game none") != std::string::npos);
   CHECK(report.find("world                        1       2.0") != std::string::npos);
}
