/// @file
/// The Test save panel: saves made by hand, to start the game with a full bag or some creatures.
#include <algorithm>
#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/content/test_save_parts.h"
#include "battle_panels/fields.h"
#include "battles/structure/step_effects.h"
#include "battles/test_saves/save_steps.h"
#include "battles/test_saves/test_save_files.h"
#include "collections.h"
#include "files.h"
#include "scripts/save_shapes.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int kCountedColumn = 1;
constexpr const char* kShapesTitle = "Save shapes (script banks)";

class TestSavePanel : public ContentPanel
{
public:
   explicit TestSavePanel(BattlePage& page)
      : ContentPanel(page, "test_save", "Test save (Bag)"), bag_(*this, changer()), boxes_(*this, changer()),
        nursery_(*this, changer()), block_(*this, changer()), steps_(*this, "steps")
   {
   }

   void reset() override
   {
      ContentPanel::reset();
      save_.reset();
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<std::filesystem::path> all = test_save_files::all(battle);
      bool is_there = save_ != nullptr && std::ranges::find(all, save_->path()) != all.end();

      if (!is_there)
      {
         save_ = all.empty() ? nullptr : test_save_files::open(all.front());
      }

      std::vector<Node> parts = {files(all)};

      if (save_ == nullptr)
      {
         parts.push_back(nodes::label("No test save: New makes one."));
      }
      else
      {
         std::vector<std::string> problems = test_save_files::problems(*save_, battle);
         parts.push_back(fields::verdict(problems.empty() ? std::nullopt : std::optional(join(problems, "; ")),
                                         "The bag fits the battle data.").with({.key = "problems"}));
         parts.push_back(bag_.node(battle, *save_));
         parts.push_back(boxes_.node(battle, *save_));
         parts.push_back(counters(battle));
         parts.push_back(nursery_.node(battle, *save_));
         parts.push_back(block_.node(*save_));
      }

      parts.push_back(shapes(battle));
      return nodes::scroll(nodes::column(parts)).with({.fills = true});
   }

private:
   ChangeSave changer()
   {
      return [this](const std::string& label, const std::function<void(Document&)>& change)
      {
         if (save_ == nullptr)
         {
            return;
         }

         // Every change is written at once: a test save is a tool, not a part of the game.
         try_change(label, [&]
         {
            save_->edit(label, [&] { change(*save_); });
            save_->save();
         });
      };
   }

   Node files(const std::vector<std::filesystem::path>& all)
   {
      int now = save_ != nullptr ? place_of_first(all, [&](const std::filesystem::path& one)
      {
         return one == save_->path();
      }) : -1;
      return fields::row({
         nodes::choice_at("Test save",
                          mapped(all, [](const std::filesystem::path& one) { return one.stem().string(); }),
                          now, [this, all](int index)
         {
            try_change("Test save", [&] { save_ = test_save_files::open(at(all, index)); });
         }),
         nodes::button("New", [this]
         {
            ask_name("New test save", "", [this](const std::string& name)
            {
               try_change("New test save", [&] { save_ = test_save_files::create(project(), name); });
            });
         }),
         nodes::button("Export", [this] { write_image(); })
            .with({.tip = "Write the engine save image of this bag and its boxes", .enabled = save_ != nullptr}),
      });
   }

   void write_image()
   {
      constexpr const char* kTitle = "Export save image";
      ask_target({.title = kTitle, .extensions = {"sav"}, .name = save_->path().stem().string() + ".sav"},
                 [this](const std::filesystem::path& path)
      {
         try_change(kTitle, [&]
         {
            Bytes image = test_save_files::image(*save_, project());
            write_file(path, image);
            report(message("wrote ", path.string(), " (", image.size(), " B)"));
         });
      });
   }

   Node counters(const BattleProject& battle)
   {
      std::map<std::string, int64_t> given = save_steps::of(*save_);
      std::vector<StepEffectRow> rows = step_effects::rows(battle);
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         std::optional<int64_t> number = fields::typed(text);

         if (column == kCountedColumn && number)
         {
            changer()("Step counter", [&](Document& one)
            {
               save_steps::set(one, project(), at(rows, row).name, *number);
            });
         }
      };
      return fields::group("Step counters (steps counted towards each step effect's next run)", {
         steps_.node({{.title = "Step effect"}, {.title = "Counted", .is_text = true}, {.title = "Every"},
                      {.title = "Next run in"}}, mapped(rows, [&](const StepEffectRow& row)
         {
            int64_t counted = given.contains(row.name) ? given.at(row.name) : 0;
            return Cells{{row.name}, {std::to_string(counted)}, {std::to_string(row.every)},
                         {std::to_string(std::max<int64_t>(row.every - counted, 0))}};
         }), actions),
      });
   }

   Node shapes(const BattleProject& battle)
   {
      std::optional<std::filesystem::path> scripts = battle.scripts_file();

      if (!scripts)
      {
         return fields::group(kShapesTitle,
                              {nodes::label("(the game has no scripts manifest: no script banks in its save)")});
      }

      std::string shown;

      try
      {
         shown = join(save_shapes::lines(*scripts, battle.engine()()), "\n");
      }
      catch (const StudioError& error)
      {
         shown = error.what();
      }

      return fields::group(kShapesTitle, {
         nodes::label(shown, TextStyle::Mono).with({.key = "shapes"}),
         nodes::row({nodes::button("Record shapes", [this, scripts]
         {
            try_change("Record shapes", [&]
            {
               int count = save_shapes::record(*scripts, project().engine()());
               report(message("save history: ", count, " shapes added"));
            });
         }).with({.tip = "Add the shapes the save history lacks: older saves keep loading after flags or variables "
                         "change"})}),
      });
   }

   std::shared_ptr<Document> save_;   ///< The one shown, or null.
   BagPart bag_;
   BoxedPart boxes_;
   KeptPart nursery_;
   GameBlockPart block_;
   RowPart steps_;
};

} // namespace

std::unique_ptr<BattlePanel> test_save_panel(BattlePage& page)
{
   return std::make_unique<TestSavePanel>(page);
}

} // namespace jasper::battle_edits::views
