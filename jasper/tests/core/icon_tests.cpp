/// @file
/// Tests of the icons that buttons and pages show.
#include <filesystem>

#include "checks.h"
#include "files.h"
#include "panels/icon_names.h"

using namespace jasper;

TEST(the_first_words_of_a_button_choose_its_icon)
{
   CHECK_EQUAL("add", icon_of_button("Add layer..."));
   CHECK_EQUAL("remove", icon_of_button("Remove"));
   CHECK_EQUAL("build", icon_of_button("Build starter_game"));
   CHECK_EQUAL("debug", icon_of_button("Build and Debug starter_game"));
   CHECK_EQUAL("play", icon_of_button("Run part"));
   CHECK_EQUAL("open", icon_of_button("Browse\u2026"));
}

TEST(a_button_without_an_action_known_has_no_icon)
{
   CHECK_EQUAL("", icon_of_button("Addition"));
   CHECK_EQUAL("", icon_of_button("Recipe"));
   CHECK_EQUAL("", icon_of_button(""));
}

TEST(a_page_has_its_icon)
{
   CHECK_EQUAL("world", icon_of_page("World"));
   CHECK_EQUAL("", icon_of_page("Worlds"));
}

TEST(every_icon_named_is_in_the_resources)
{
   std::filesystem::path file = std::filesystem::path(JASPER_STUDIO_FOLDER) / "../../jasper/src/app/icons.rdef";
   std::string resources = read_text_file(file);

   for (std::string_view name : icons_in_use())
   {
      CHECK(resources.find("\"" + std::string(name) + "\"") != std::string::npos);
   }
}
