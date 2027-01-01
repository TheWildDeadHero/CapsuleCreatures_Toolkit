/// @file
/// Uses the Code page and Field frame tabs of the Project page as a person does.
#include "checks.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_page.h"
#include "panels/silent_host.h"
#include "project_panels/code_page_panel.h"
#include "project_panels/field_frame_panel.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;

namespace
{

constexpr std::string_view kProject = R"({"schema": "capsule.project/1", "name": "tiny",
  "assets": "data/assets.json", "scripts": "data/scripts.json", "battle": "data/battle.json"})";

constexpr std::string_view kAssets = R"({"schema": "capsule.assets/1", "assets": [
  {"key": "text.a", "kind": "text", "text": "B\u00e9"}]})";

constexpr std::string_view kBattle = R"({"schema": "capsule.battle/1", "structure": "structure.json",
  "moves": [{"name": "Tackle"}], "terms": {"creature": "Pok\u00e9"}, "messages": {"hi": "{user}: hi \u2019"}})";

constexpr std::string_view kStructure =
   R"({"schema": "capsule.structure/1", "stats": [{"name": "hp", "label": "\u00c9"}]})";

constexpr std::string_view kPage = R"({"schema": "capsule.codepage/1", "id": "en", "ranges": [
  {"first": "0x20", "chars": " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ"},
  {"first": "0x61", "chars": "abcdefghijklmnopqrstuvwxyz"}]})";

constexpr std::string_view kField =
   "{\n"
   " \"schema\": \"capsule.field/1\",\n"
   " \"frame\": [\n"
   "  \"clock\",\n"
   "  {\n"
   "   \"first\": [\n"
   "    {\n"
   "     \"when\": \"warping\",\n"
   "     \"do\": [\n"
   "      \"warp\"\n"
   "     ]\n"
   "    },\n"
   "    {\n"
   "     \"else\": [\n"
   "      \"walk\"\n"
   "     ]\n"
   "    }\n"
   "   ]\n"
   "  },\n"
   "  \"draw\"\n"
   " ]\n"
   "}\n";

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   UserSettings settings;
   ProjectPage page{settings, {}};

   explicit Open(const char* tab)
   {
      files.write("engine/src/script/script_vm.json", R"({"ops": []})");
      files.write("engine/src/overworld/field_default.json", kField);
      files.write("engine/assets/text/ascii.codepage.json", kPage);
      files.write("engine/assets/fonts/default_8x8.txt", "# a font\n0x41 .###. #...# #...# ##### #...# #...# #...#\n");
      files.write("game/reference/project.json", kProject);
      files.write("game/data/assets.json", kAssets);
      files.write("game/data/battle.json", kBattle);
      files.write("game/data/structure.json", kStructure);
      page.set_host(&host);
      page.open(files.path("game/reference/project.json"));
      page.show_tab(tab);
   }

   json::Object saved(const std::string& name)
   {
      page.save();
      return json::load(files.path("game/" + name));
   }

   bool shows(const std::string& part)
   {
      return join(labels_of(page.view()), "\n").find(part) != std::string::npos;
   }
};

/// The texts of a list and what is inside its entries, one to a line, indented.
std::string outline(const std::vector<ListEntry>& entries, const std::string& indent = "")
{
   std::string text;

   for (const ListEntry& entry : entries)
   {
      text += indent + entry.text + "\n" + outline(entry.entries, indent + " ");
   }

   return text;
}

/// Clicks the cell of a code.
void choose_code(Open& open, int code)
{
   constexpr int kSide = 16;
   constexpr int kCell = 12;
   PictureNode grid = picture_of(open.page.view(), CodePagePanel::kGrid);
   grid.on_event({PictureEvent::Kind::Press, code % kSide * kCell, code / kSide * kCell});
}

} // namespace

TEST(a_game_gets_its_own_code_page_and_maps_what_its_texts_need)
{
   Open open(ProjectPage::kCodePage);
   ListNode missing = list_of(open.page.view(), CodePagePanel::kMissing);
   CHECK_EQUAL(outline(missing.entries), "é  U+00E9\n’  U+2019\nÉ  U+00C9\n");
   CHECK_EQUAL(missing.entries.front().detail, "assets: text.a; battle: term creature (one); "
                                               "battle: term creature (many)");
   CHECK(open.shows("missing glyphs for code page 'en': 0x20"));

   press(open.page.view(), "Give the game its own code page");
   CHECK(open.page.project()->data().child("text")->get("language").is("en"));
   choose_code(open, 0x80);
   list_of(open.page.view(), CodePagePanel::kMissing).select("é");
   press(open.page.view(), "Give it the selected code");
   CHECK(open.shows("0x80: é  U+00E9 (the font has no glyph for it)"));
   CHECK_EQUAL(open.page.undo_label().value_or(""), "Set 0x80");

   list_of(open.page.view(), CodePagePanel::kMissing).select("’");
   open.host.answer("'");
   press(open.page.view(), "Alias...");
   choose_code(open, 'C');
   press(open.page.view(), "Unset");
   json::Object page = open.saved("data/text/en.codepage.json");
   CHECK(page.get("map") == json::Value(json::Object({{"0x80", "é"}})));
   CHECK(page.get("aliases") == json::Value(json::Object({{"’", "'"}})));
   CHECK_EQUAL(page.objects("ranges").at(1)->text_or("first", ""), "0x44");
   CHECK_EQUAL(outline(list_of(open.page.view(), CodePagePanel::kMissing).entries), "É  U+00C9\nC  U+0043\n");
}

TEST(a_code_page_the_engine_refuses_is_not_made)
{
   Open open(ProjectPage::kCodePage);
   press(open.page.view(), "Give the game its own code page");
   choose_code(open, ' ');
   press(open.page.view(), "Unset");
   CHECK_EQUAL(open.host.asked().size(), 1u);
   CHECK(open.shows("0x20:    U+0020"));
   CHECK(!open.page.undo_label());
}

TEST(the_frame_of_a_field_profile_is_changed_as_a_tree)
{
   Open open(ProjectPage::kField);
   CHECK(open.shows("the engine's default (read only)"));
   press(open.page.view(), "Give the game its own profile");
   std::string start = outline(list_of(open.page.view(), FieldFramePanel::kTree).entries);
   CHECK_EQUAL(read_text_file(open.files.path("game/reference/field.json")), kField);
   CHECK(open.page.project()->data().get("field").is("reference/field.json"));

   list_of(open.page.view(), FieldFramePanel::kTree).select("0");
   enter(open.page.view(), FieldFramePanel::kHookName, "my_hook");
   press(open.page.view(), "Add hook");
   list_of(open.page.view(), FieldFramePanel::kTree).select("2,0");
   press(open.page.view(), "Remove");
   json::Object profile = open.saved("reference/field.json");
   CHECK((*profile.array("frame"))[1].is("hook:my_hook"));
   CHECK_EQUAL((*profile.array("frame"))[2].object()->array("first")->size(), 1u);
   open.page.undo();
   open.page.undo();
   CHECK_EQUAL(outline(list_of(open.page.view(), FieldFramePanel::kTree).entries), start);
}

TEST(the_warp_and_the_steps_of_a_field_profile_are_changed)
{
   Open open(ProjectPage::kField);
   press(open.page.view(), "Give the game its own profile");
   show_tab(open.page.view(), FieldFramePanel::kWarp);
   enter(open.page.view(), "leave", "cover_a, cover_b");
   enter_number(open.page.view(), "Covered frames (0: it loads the frame it is covered)", 2);
   table_of(open.page.view(), FieldFramePanel::kFrameHooks).commit(1, 1, "second");
   show_tab(open.page.view(), FieldFramePanel::kSteps);
   enter(open.page.view(), FieldFramePanel::kStepHook, "pick_script");
   pick(open.page.view(), "step", "on_step: a finished step: the game's hook may name a script (hook)");
   size_t count = list_of(open.page.view(), FieldFramePanel::kStepList).entries.size();
   press(open.page.view(), "Add");
   CHECK_EQUAL(list_of(open.page.view(), FieldFramePanel::kStepList).entries.size(), count + 1);
   std::string text = json::format_flat(open.saved("reference/field.json").get("warp"));
   CHECK(text.find("cover_a") != std::string::npos && text.find("second") != std::string::npos);
}
