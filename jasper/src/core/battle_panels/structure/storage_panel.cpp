/// @file
/// The Storage panel: the boxes creatures wait in.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/storage.h"
#include "battles/test_saves/save_report.h"
#include "collections.h"
#include "compilers/battles/storage_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int64_t kMost = 4096;
constexpr const char* kNote =
   "A recruit with a full party goes to the storage boxes (the current box first); the script statements deposit_box, "
   "withdraw_box, count_boxed and open_boxes move creatures between the party and the boxes. Saved games keep every "
   "slot: changing the boxes or the record layout makes older saves another game's.";

class StoragePanel : public BattlePanel
{
public:
   explicit StoragePanel(BattlePage& page) : BattlePanel(page, "storage", "Storage"), boxes_(*this, "boxes")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      bool is_stated = storage::is_stated(battle);
      int64_t count = storage::sizes(battle).first;
      auto [save, is_too_large] = save_report::of(battle);
      return fields::page({
         fields::note(kNote),
         nodes::label(is_stated ? message(count, " storage boxes.")
                                : "No storage boxes: a recruit with a full party has no room."),
         fields::row({
            nodes::button("Enable", [this] { edit("Enable storage", [&] { storage::enable(project()); }); })
               .with({.tip = "Give the structure storage boxes", .enabled = !is_stated}),
            nodes::button("Disable", [this] { edit("Disable storage", [&] { storage::disable(project()); }); })
               .with({.tip = "Take the storage boxes out", .enabled = is_stated}),
         }),
         is_stated ? std::optional(form(battle)) : std::nullopt,
         fields::note_or_error(save, is_too_large).with({.key = "save"}),
      });
   }

private:
   Node form(const BattleProject& battle)
   {
      auto [count, size] = storage::sizes(battle);
      auto [budget, is_over] = storage::budget(battle);
      std::optional<std::string> pattern = storage::pattern(battle);
      RowActions actions;
      actions.commit = [this](int row, int, const std::string& text)
      {
         edit("Rename box", [&] { storage::rename(project(), row, trimmed(text)); });
      };
      Rows cells;

      for (const std::string& name : storage::names(battle))
      {
         int64_t box = static_cast<int64_t>(cells.size());
         cells.push_back({{std::to_string(box)}, {name}, {std::to_string(box * size)}, {std::to_string(size)}});
      }

      std::string names_tip = message("One name for every box, ", battles::StorageInfo::kNumber, " the box number");
      return nodes::column({
         fields::row({
            size_field("Boxes", storage::kCount, count),
            size_field("Slots per box", storage::kSize, size),
            nodes::text("Names", pattern.value_or(""), [this](const std::string& text)
            {
               edit("Storage names", [&] { storage::set_pattern(project(), trimmed(text)); });
            }).with({.tip = pattern ? names_tip : names_tip + " (now every box has its own name)"}),
         }),
         boxes_.node({{.title = "#"}, {.title = "Name", .is_text = true}, {.title = "First slot"}, {.title = "Slots"}},
                     std::move(cells), actions),
         fields::note_or_error(budget, is_over),
      });
   }

   Node size_field(const std::string& label, const std::string& key, int64_t value)
   {
      return nodes::number(label, value, 1, kMost, [this, key](int64_t given)
      {
         edit("Storage " + key, [&] { storage::set(project(), key, given); });
      });
   }

   RowPart boxes_;
};

} // namespace

std::unique_ptr<BattlePanel> storage_panel(BattlePage& page)
{
   return std::make_unique<StoragePanel>(page);
}

} // namespace jasper::battle_edits::views
