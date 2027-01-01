/// @file
/// See test_save_files.h.
#include "battles/test_saves/test_save_files.h"

#include <algorithm>

#include "battles/bench/scenario_files.h"
#include "battles/entry_tools.h"
#include "battles/test_saves/save_bag.h"
#include "battles/test_saves/save_boxes.h"
#include "battles/test_saves/save_nursery.h"
#include "battles/test_saves/save_sections.h"
#include "battles/test_saves/save_steps.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "documents/document.h"
#include "files.h"
#include "saves/game_block.h"
#include "saves/save_image.h"

namespace jasper::battle_edits::test_save_files
{

namespace
{

constexpr const char* kFolder = "testsaves";
constexpr const char* kSuffix = ".json";
constexpr const char* kNursery = "nursery";
constexpr uint8_t kSeveralNurseries = 2;    ///< The version of a section with more than one nursery.

std::filesystem::path folder(const BattleProject& project)
{
   return scenario_files::game_folder(project) / kFolder;
}

std::optional<std::string> platform(const BattleProject& project)
{
   try
   {
      std::vector<std::string> targets = project.targets();
      return targets.empty() ? std::nullopt : std::optional(targets.front());
   }
   catch (const DocumentError&)
   {
      return std::nullopt;
   }
}

std::map<int, std::vector<BagSlot>> bag(const Document& save, const battles::BattleInfo& battle)
{
   std::vector<std::string> pockets = mapped(battle.inventory.pockets, &battles::PocketInfo::name);
   std::vector<std::string> items = battle.names["items"];
   std::map<int, std::vector<BagSlot>> found;

   for (const auto& [pocket, slots] : save_bag::of(save))
   {
      found[index_of(pockets, pocket)] = mapped(slots, [&](const json::Object* slot)
      {
         return BagSlot{battles::position(items, slot->get(save_bag::kItem)) + 1,
                        static_cast<int>(slot->integer(save_bag::kCount, 0))};
      });
   }

   return found;
}

} // namespace

std::vector<std::filesystem::path> all(const BattleProject& project)
{
   std::vector<std::filesystem::path> found;
   std::filesystem::path from = folder(project);

   if (!std::filesystem::is_directory(from))
   {
      return found;
   }

   for (const std::filesystem::directory_entry& one : std::filesystem::directory_iterator(from))
   {
      if (one.path().extension() == kSuffix)
      {
         found.push_back(one.path());
      }
   }

   std::ranges::sort(found);
   return found;
}

std::shared_ptr<Document> create(const BattleProject& project, const std::string& name)
{
   std::string stem = trimmed(name);

   if (stem.ends_with(kSuffix))
   {
      stem.resize(stem.size() - std::string_view(kSuffix).size());
   }

   if (stem.empty() || stem.find('/') != std::string::npos || stem.starts_with('.'))
   {
      deny(battles::quote(name), ": a test save's name is a plain file name (no folders)");
   }

   std::filesystem::path path = folder(project) / (stem + kSuffix);

   if (is_there(path))
   {
      deny(path.filename().string(), " already exists");
   }

   auto made =
      std::make_shared<Document>(json::Object{{"schema", kSchema}, {"pockets", json::Object()}}, path, kSchema);
   made->save();
   return made;
}

std::shared_ptr<Document> open(const std::filesystem::path& path)
{
   return Document::open(path, kSchema);
}

std::vector<std::string> problems(const Document& save, const BattleProject& project)
{
   std::vector<std::string> found = save_bag::problems(save, project);
   append(found, save_boxes::problems(save, project));
   append(found, save_steps::problems(save, project));
   append(found, save_nursery::problems(save, project));
   append(found, game_block::check(save));
   return found;
}

Bytes image(const Document& save, const BattleProject& project)
{
   if (std::vector<std::string> wrong = problems(save, project); !wrong.empty())
   {
      deny("the test save does not check: ", join(wrong, "; "));
   }

   BattleProject::Compiled compiled = project.compile(platform(project));

   if (!compiled.battle)
   {
      deny("the battle data does not compile: ", compiled.problem.value_or(""));
   }

   const battles::BattleInfo& battle = *compiled.battle;
   std::vector<SaveShape> shapes = script_shapes(project);
   std::map<std::string, int64_t> steps = save_steps::variables(save);

   if (!steps.empty() && shapes.empty())
   {
      deny("the test save's step counters need the game's scripts (their implicit variables)");
   }

   SaveSections sections(battle);
   SaveImage made;
   made.sections["bag"] = sections.bag(bag(save, battle));
   made.sections["party"] = sections.party();
   made.sections["boxes"] = sections.boxes(save_boxes::records(save, battle), save_boxes::current(save));
   made.sections["script"] = SaveSections::scripts(shapes, steps);
   made.sections[kNursery] = sections.nurseries(save_nursery::records(save, battle));
   made.sections["contacts"] = sections.contacts();

   if (battle.combine.nurseries.size() > 1)
   {
      made.versions[kNursery] = kSeveralNurseries;
   }

   return game_block::with_block(made.bytes(), save);
}

std::vector<SaveShape> script_shapes(const BattleProject& project)
{
   std::optional<std::filesystem::path> scripts = project.scripts_file();

   if (!scripts)
   {
      return {};
   }

   try
   {
      return save_shapes::of(*scripts, project.engine()());
   }
   catch (const StudioError& error)
   {
      deny("the game's scripts do not compile: ", error.what());
   }
}

} // namespace jasper::battle_edits::test_save_files
