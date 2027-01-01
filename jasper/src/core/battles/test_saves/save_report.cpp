/// @file
/// See save_report.h.
#include "battles/test_saves/save_report.h"

#include <algorithm>

#include "battles/test_saves/test_save_files.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "errors.h"

namespace jasper::battle_edits::save_report
{

namespace
{

using battles::BattleInfo;

constexpr const char* kPlatform = "gba";
constexpr int kRoom = 0x10000;
constexpr int kUnit = 0x1000;       ///< What the save's memory is erased in.
constexpr int kCopies = 2;
constexpr int kHeaderBytes = 32;
constexpr int kSectionBytes = 12;

int bytes_of_bag(const BattleInfo& battle)
{
   constexpr int kHead = 1;
   constexpr int kPocket = 2;
   constexpr int kSlot = 6;
   return kHead + count_of(battle.inventory.pockets) * kPocket + battle.inventory.slot_count() * kSlot;
}

int bytes_of_party(const BattleInfo& battle)
{
   constexpr int kHead = 7;
   return kHead + battle.layout.party_size * battle.layout.bytes;
}

int bytes_of_boxes(const BattleInfo& battle)
{
   constexpr int kHead = 10;
   int slots = battle.storage.slots();
   return slots == 0 ? 0 : kHead + battles::StorageInfo::used_bytes(slots) + slots * battle.layout.box_bytes;
}

int bytes_of_scripts(const std::vector<SaveShape>& shapes)
{
   constexpr int kHead = 1;
   constexpr int kBank = 7;
   int bytes = 0;

   for (const SaveShape& shape : shapes)
   {
      bytes += shape.bytes > 0 ? kBank + shape.bytes : 0;
   }

   return bytes > 0 ? kHead + bytes : 0;
}

int bytes_of_nurseries(const BattleInfo& battle)
{
   constexpr int kHead = 9;
   constexpr int kHeadOfSeveral = 7;
   constexpr int kNursery = 7;
   constexpr int kSlot = 5;
   const std::vector<battles::NurseryInfo>& all = battle.combine.nurseries;
   int record = battle.layout.bytes;
   int bytes = all.size() == 1 ? kHead : kHeadOfSeveral + count_of(all) * kNursery;

   for (const battles::NurseryInfo& one : all)
   {
      bytes += one.slots * (kSlot + record) + record;
   }

   return all.empty() ? 0 : bytes;
}

int bytes_of_contacts(const BattleInfo& battle)
{
   constexpr int kHead = 7;
   constexpr int kList = 5;
   constexpr int kContact = 12;

   if (!battle.calls)
   {
      return 0;
   }

   return kHead + count_of(battle.calls->lists) * kList +
          battle.calls->contacts * (kContact + battle.layout.bytes);
}

std::pair<std::string, bool> report(const BattleInfo& battle, const std::vector<SaveShape>& shapes)
{
   int boxes = bytes_of_boxes(battle);
   int script = bytes_of_scripts(shapes);
   int size = kHeaderBytes;

   for (int bytes : {bytes_of_bag(battle), bytes_of_party(battle), boxes, script, bytes_of_nurseries(battle),
                     bytes_of_contacts(battle)})
   {
      size += bytes > 0 ? kSectionBytes + bytes : 0;
   }

   int units = (size + kUnit - 1) / kUnit;
   int copies = std::min(kCopies, kRoom / (units * kUnit));
   return {message("save image ", size, " of ", kRoom, " B (boxes ", boxes, " B, script ", script, " B; ", copies,
                   " copies, ", kPlatform, ")"),
           size > kRoom || copies < kCopies};
}

} // namespace

std::pair<std::string, bool> of(const BattleProject& project)
{
   BattleProject::Compiled compiled = project.compile(kPlatform);

   if (!compiled.battle)
   {
      return {message("the battle data does not compile: ", compiled.problem.value_or("")), true};
   }

   try
   {
      return report(*compiled.battle, test_save_files::script_shapes(project));
   }
   catch (const DocumentError& error)
   {
      return {error.what(), true};
   }
}

} // namespace jasper::battle_edits::save_report
