/// @file
/// Uses the Assets page as a person does, on a small game with a small engine beside it.
#include <algorithm>

#include "asset_panels/affine_panel.h"
#include "asset_panels/scanline_panel.h"
#include "asset_panels/sprite_panel.h"
#include "asset_panels/text_panel.h"
#include "assets/asset_list.h"
#include "assets/texts/screen_picture.h"
#include "checks.h"
#include "compilers/png_file.h"
#include "pages/assets_page.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;

namespace
{

constexpr std::string_view kPage = R"({
  "schema": "capsule.codepage/1", "id": "tiny", "name": "Tiny",
  "ranges": [{"first": "0x20", "chars": " "}, {"first": "0x30", "chars": "0123456789"},
             {"first": "0x41", "chars": "AB"}], "map": {}, "aliases": {}
})";

constexpr std::string_view kManifest = R"({
  "schema": "capsule.assets/1",
  "assets": [
    {"key": "text:HELLO", "kind": "text", "text": "AB"},
    {"key": "text:CREDITS HEAD 01", "kind": "text", "text": "A"},
    {"key": "text:CREDITS NAMES 01", "kind": "text", "text": "B"}
  ]
})";

constexpr Rgb kInk = {248, 0, 0};
constexpr int kSide = 16;

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   UserSettings settings;
   AssetsPage page{settings};
   std::string status;

   Open()
   {
      files.write("engine/src/script/script_vm.json", "{}");
      files.write("engine/assets/text/ascii.codepage.json", kPage);
      files.write("game/assets.json", kManifest);

      files.write("pictures/notes.txt", "");
      PixelImage image = PixelImage::blank(kSide, kSide);
      image.set(0, kInk);
      png::write(files.path("pictures/walk_1.png"), image);
      page.set_host(&host);
      page.on_status = [this](const std::string& line) { status = line; };
      page.open(files.path("game/assets.json"));
      run_checks();
   }

   void run_checks()
   {
      for (int i = 0; i < kSide; i++)
      {
         host.run_waiting();
      }
   }

   bool shows(const std::string& text)
   {
      return std::ranges::any_of(labels_of(page.view()), [&](const std::string& label)
      {
         return label.find(text) != std::string::npos;
      });
   }

   const json::Object* asset(const std::string& key) const
   {
      return asset_list::find(page.session()->manifest().data(), key);
   }
};

} // namespace

TEST(assets_page_makes_a_sprite_from_an_image)
{
   Open open;
   CHECK(open.shows("3 assets"));
   open.host.answer(open.files.path("pictures/walk_1.png").string());
   open.host.answer([](Panel& form) { enter(form.view(), "Sprite key", "sprite:WALK"); });
   press(open.page.view(), "From images...");

   const json::Object* sprite = open.asset("sprite:WALK");
   CHECK(sprite != nullptr);
   CHECK_EQUAL(sprite->array("frames")->size(), size_t{1});

   open.run_checks();
   CHECK(open.shows("4 assets \u00b7 all compile"));
   CHECK(list_of(open.page.view(), SpritePanel::kSteps).entries.front().picture != nullptr);

   list_of(open.page.view(), SpritePanel::kSteps).select("0");
   press(open.page.view(), "Duplicate");
   CHECK_EQUAL(list_of(open.page.view(), SpritePanel::kSteps).entries.size(), size_t{2});

   open.page.undo();
   CHECK_EQUAL(list_of(open.page.view(), SpritePanel::kSteps).entries.size(), size_t{1});

   press(open.page.view(), "play");
   CHECK(open.shows("frame 0"));
   open.page.leave();
}

TEST(assets_page_edits_texts_as_one_step)
{
   Open open;
   open.page.show_tab(AssetsPage::kTexts);
   CHECK_EQUAL(list_of(open.page.view(), TextPanel::kTexts).entries.size(), size_t{1});

   std::string field = std::string(TextPanel::kText) + "text:HELLO";
   code_of(open.page.view(), field).commit("ABB");
   code_of(open.page.view(), field).commit("ABBx");
   CHECK_EQUAL(open.asset("text:HELLO")->text_or("text", ""), "ABBx");
   CHECK_EQUAL(code_of(open.page.view(), field).color("ABBx").size(), size_t{1});
   CHECK(open.shows("error:"));

   open.page.undo();
   CHECK_EQUAL(open.asset("text:HELLO")->text_or("text", ""), "AB");
   CHECK(!open.page.undo_label().has_value());
}

TEST(assets_page_shows_every_tab)
{
   Open open;
   TabsNode tabs = std::get<TabsNode>(open.page.view().children().front().kind);

   for (const TabsNode::Tab& tab : tabs.tabs)
   {
      open.page.show_tab(tab.id);
      labels_of(open.page.view());
   }

   open.page.show_tab(AssetsPage::kCredits);
   press(open.page.view(), "Add page");
   CHECK(open.asset("text:CREDITS HEAD 02") != nullptr);

   open.page.show_tab(AssetsPage::kManifest);
   press(open.page.view(), "Check");
   CHECK(open.shows("Does not compile: asset 3"));
}

TEST(affine_panel_edits_saves_and_exports)
{
   Open open;
   open.page.show_tab(AssetsPage::kAffine);
   press(open.page.view(), "add animation");
   enter(open.page.view(), AffinePanel::kName, "wobble");
   ListNode names = list_of(open.page.view(), AffinePanel::kAnimations);
   CHECK(std::ranges::any_of(names.entries, [](const ListEntry& entry) { return entry.text == "wobble"; }));

   press(open.page.view(), "add command");
   size_t rows = table_of(open.page.view(), AffinePanel::kCommands).rows.size();
   CHECK_EQUAL(rows, size_t{2});
   table_of(open.page.view(), AffinePanel::kCommands).commit(1, 1, "0x80");
   CHECK_EQUAL(table_of(open.page.view(), AffinePanel::kCommands).rows[1][1].text, "128");
   table_of(open.page.view(), AffinePanel::kCommands).commit(1, 1, "wide");
   CHECK_EQUAL(open.status, "x_scale: 'wide' is not a number");

   open.page.undo();
   CHECK(table_of(open.page.view(), AffinePanel::kCommands).rows[1][1].text != "128");

   press(open.page.view(), "Up");
   CHECK(open.shows("No problems"));
   open.host.answer(open.files.path("game/spin.affine.json").string());
   press(open.page.view(), "Save as...");
   CHECK(std::filesystem::exists(open.files.path("game/spin.affine.json")));
   open.host.answer(open.files.path("game/affine_anims.h").string());
   press(open.page.view(), "Export C++...");
   CHECK_EQUAL(open.status, "Wrote affine_anims.h");
   CHECK(std::filesystem::exists(open.files.path("game/affine_anims.h")));
}

TEST(scanline_panel_makes_a_table_for_every_line)
{
   Open open;
   open.page.show_tab(AssetsPage::kScanline);
   size_t lines = table_of(open.page.view(), ScanlinePanel::kTable).rows.size();
   CHECK(lines > static_cast<size_t>(screen_picture::kHeight));
   enter_number(open.page.view(), "First line", 170);
   enter_number(open.page.view(), "Line after the last", 10);
   CHECK(open.shows("do not make a table"));
}
