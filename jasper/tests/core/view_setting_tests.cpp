/// @file
/// Tests of the choice between the views and what is kept about their windows.
#include "checks.h"
#include "pages/studio.h"
#include "settings/view_setting.h"
#include "temporary_folder.h"
#include "test_world.h"

using namespace jasper;

TEST(no_view_is_chosen_before_the_first_start)
{
   CHECK(!chosen_view(UserSettings()));
}

TEST(the_chosen_view_and_the_windows_are_remembered)
{
   TemporaryFolder folder("view-setting");
   std::filesystem::path file = folder.path() / "settings.json";

   {
      UserSettings settings(file);
      choose_view(settings, StudioView::Python);
      keep_window_place(settings, "world", {-20, 30, 800, 600});
      keep_open_windows(settings, {"world", "audio"});
   }

   UserSettings settings(file);
   CHECK(chosen_view(settings) == StudioView::Python);
   CHECK(window_place(settings, "world") == WindowPlace(-20, 30, 800, 600));
   CHECK(!window_place(settings, "audio"));
   CHECK(open_windows(settings) == std::vector<std::string>({"world", "audio"}));
   choose_view(settings, StudioView::Haiku);
   CHECK(chosen_view(settings) == StudioView::Haiku);
}

TEST(a_damaged_window_place_counts_as_none)
{
   UserSettings settings;
   settings.set("window world", "10 20 wide");
   CHECK(!window_place(settings, "world"));
   settings.set("window world", "10 20 0 0");
   CHECK(!window_place(settings, "world"));
}

TEST(a_studio_without_a_game_has_no_name)
{
   Studio studio(nullptr);
   CHECK_EQUAL("", studio.name());
   CHECK_EQUAL(0, studio.openings());
}
