using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;

namespace Jade.Core.Battles.TestSaves;

/// <summary>What a save of a game takes, and whether it fits the device.</summary>
internal static class SaveReport
{
   private const string PLATFORM = "gba";
   private const int ROOM = 0x10000;
   private const int UNIT = 0x1000;
   private const int COPIES = 2;
   private const int HEADER_BYTES = 32;
   private const int SECTION_BYTES = 12;

   /// <summary>The save's size, and whether it has no room.</summary>
   public static (string text, bool is_over) of(BattleProject project)
   {
      (BattleInfo? battle, string? problem) = project.compile(PLATFORM);

      if (battle is null)
      {
         return ($"the battle data does not compile: {problem}", true);
      }

      try
      {
         return of(battle, TestSaveFiles.script_shapes(project));
      }
      catch (DocumentError error)
      {
         return (error.Message, true);
      }
   }

   private static (string text, bool is_over) of(BattleInfo battle, List<SaveShape> shapes)
   {
      int boxes = bytes_of_boxes(battle);
      int script = bytes_of_scripts(shapes);
      int size = HEADER_BYTES + ((int[])[bytes_of_bag(battle), bytes_of_party(battle), boxes, script,
                                         bytes_of_nurseries(battle), bytes_of_contacts(battle)])
         .Where(bytes => bytes > 0).Sum(bytes => SECTION_BYTES + bytes);
      int copies = Math.Min(COPIES, ROOM / ((size + UNIT - 1) / UNIT * UNIT));
      return ($"save image {size} of {ROOM} B (boxes {boxes} B, script {script} B; {copies} copies, {PLATFORM})",
              size > ROOM || copies < COPIES);
   }

   private static int bytes_of_bag(BattleInfo battle)
   {
      const int HEAD = 1;
      const int POCKET = 2;
      const int ENTRY = 6;
      return HEAD + battle.inventory.pockets.Count * POCKET + battle.inventory.slot_count * ENTRY;
   }

   private static int bytes_of_party(BattleInfo battle)
   {
      const int HEAD = 7;
      return HEAD + battle.layout.party_size * battle.layout.bytes;
   }

   private static int bytes_of_boxes(BattleInfo battle)
   {
      const int HEAD = 10;
      int slots = battle.storage.slots;
      return slots == 0 ? 0 : HEAD + StorageCompiler.used_bytes(slots) + slots * battle.layout.box_bytes;
   }

   private static int bytes_of_scripts(List<SaveShape> shapes)
   {
      const int HEAD = 1;
      const int BANK = 7;
      int bytes = shapes.Where(shape => shape.bytes > 0).Sum(shape => BANK + shape.bytes);
      return bytes > 0 ? HEAD + bytes : 0;
   }

   private static int bytes_of_nurseries(BattleInfo battle)
   {
      const int HEAD = 9;
      const int HEAD_OF_SEVERAL = 7;
      const int ENTRY = 7;
      const int SLOT = 5;
      IReadOnlyList<NurseryInfo> all = battle.combine.nurseries;
      int record = battle.layout.bytes;
      int head = all.Count == 1 ? HEAD : HEAD_OF_SEVERAL + all.Count * ENTRY;
      return all.Count == 0 ? 0 : head + all.Sum(one => one.slots * (SLOT + record) + record);
   }

   private static int bytes_of_contacts(BattleInfo battle)
   {
      const int HEAD = 7;
      const int LIST = 5;
      const int CONTACT = 12;
      return battle.calls is not CallInfo calls ? 0
         : HEAD + calls.lists.Count * LIST + calls.contacts * (CONTACT + battle.layout.bytes);
   }
}
