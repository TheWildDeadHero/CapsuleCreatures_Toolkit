/// @file
/// Fills test saves in the Test save panel and exports them as the image a game loads.
#include "battles/structure/storage.h"
#include "battles/test_saves/save_boxes.h"
#include "battles/test_saves/test_save_files.h"
#include "checks.h"
#include "files.h"
#include "saves/game_block.h"
#include "saves/save_image.h"
#include "test_battle.h"

using namespace jasper;
using namespace jasper::battle_edits;
using jasper::tests::TestBattle;

namespace
{

constexpr int64_t kBoxes = 2;
constexpr int64_t kBoxSize = 3;

struct Save : TestBattle
{
   explicit Save(const std::string& name)
   {
      project().edit("Boxes", [this] { storage::enable(project(), kBoxes, kBoxSize); });
      host.answer(name);
      press(view(), "New");
   }

   Node view()
   {
      return panel("test_save").view();
   }

   /// The save as it is on the disk.
   std::shared_ptr<Document> written(const std::string& name)
   {
      return test_save_files::open(files.path("game/testsaves/" + name + ".json"));
   }
};

} // namespace

TEST(a_new_test_save_is_filled_and_exported)
{
   Save save("run");
   press(save.view(), "Box");
   press(save.view(), "Box");
   std::shared_ptr<Document> written = save.written("run");
   std::vector<const json::Object*> boxes = save_boxes::of(*written);
   CHECK_EQUAL(boxes.size(), size_t{2});
   CHECK_EQUAL(boxes.back()->integer("slot", -1), int64_t{1});
   press(save.view(), "Unbox");
   CHECK_EQUAL(save_boxes::of(*save.written("run")).size(), size_t{1});

   std::filesystem::path image = save.files.path("run.sav");
   save.host.answer(image.string());
   press(save.view(), "Export");
   std::optional<SaveImage> read = SaveImage::read(read_file(image));
   CHECK(read && read->sections.contains("boxes"));
}

TEST(a_games_own_block_is_written_with_the_save)
{
   Save save("block");
   enter_number(save.view(), "Size", 2);
   code_of(save.view(), "hex").commit("0a 0b");
   press(save.view(), "Apply");
   std::shared_ptr<Document> written = save.written("block");
   CHECK(game_block::settings(*written) != nullptr);
   CHECK_EQUAL(code_of(save.view(), "hex").text, "0a 0b");
   press(save.view(), "remove game block");
   CHECK(game_block::settings(*save.written("block")) == nullptr);
}

TEST(a_huge_game_block_is_shown_without_its_zeros)
{
   constexpr int64_t kHuge = INT32_MAX;
   constexpr size_t kMostText = 0x20000;
   Save save("huge");
   enter_number(save.view(), "Size", kHuge);
   code_of(save.view(), "hex").commit("0a");
   press(save.view(), "Apply");
   CHECK(code_of(save.view(), "hex").text.size() < kMostText);
   CHECK(TestBattle::shows(save.view(), "2147483647 bytes (1 up to the last non-zero byte)"));
}

TEST(a_test_save_that_does_not_fit_is_refused)
{
   Save save("odd");
   std::shared_ptr<Document> written = save.written("odd");
   CHECK(tests::throws<DocumentError>([&] { save_boxes::put(*written, save.project(), "Nobody", 1); }));
   CHECK(tests::throws<DocumentError>([&] { test_save_files::create(save.project(), "odd"); }));
   CHECK(tests::throws<DocumentError>([&] { test_save_files::create(save.project(), "a/b"); }));
}
