using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Battles.TestSaves.SavedCreature;

namespace Jade.Core.Battles.TestSaves;

/// <summary>The boxed creatures of a test save. Changes work inside <see cref="Document.edit"/>.</summary>
internal static class SaveBoxes
{
   private const string BOXES = "boxes";
   private const string CURRENT = "current_box";

   /// <summary>The boxed creatures by their places.</summary>
   public static List<JsonObject> of(Document save) => save.data.objects(BOXES).OrderBy(slot_of).ToList();

   /// <summary>The box that is open.</summary>
   public static long current(Document save) => save.data.integer(CURRENT, 0);

   /// <summary>Boxes a creature: in the open box, or else the first free place.</summary>
   /// <exception cref="DocumentError">There is no room.</exception>
   public static void put(Document save, BattleProject project, string species, long level)
   {
      (long count, long size) = Storage.sizes(project);
      long slots = count * size;

      if (slots == 0)
      {
         throw new DocumentError("the structure states no storage boxes");
      }

      check_species(project, species);

      if (level < 1)
      {
         throw new DocumentError($"a level is 1 or more (got {level})");
      }

      HashSet<long> used = of(save).Select(slot_of).ToHashSet();
      long box = Math.Min(current(save), Math.Max(0, count - 1));
      long slot = first_free(box * size, (box + 1) * size) ?? first_free(0, slots) ??
                  throw new DocumentError($"every box is full ({slots} slots)");
      save.data.array_or_new(BOXES).Add(new JsonObject { [SLOT] = slot, [SPECIES] = species, [LEVEL] = level });

      long? first_free(long from, long end)
      {
         for (long at = from; at < end; at++)
         {
            if (!used.Contains(at))
            {
               return at;
            }
         }

         return null;
      }
   }

   /// <summary>Takes a creature out.</summary>
   public static void remove(Document save, long slot)
   {
      JsonObject found = find(save, slot);
      save.data.array(BOXES)!.Remove(found);
   }

   /// <summary>Makes a boxed creature an egg with some steps left, or no egg for null.</summary>
   public static void set_egg(Document save, BattleProject project, long slot, long? steps)
   {
      set_hatch(project, find(save, slot), steps);
   }

   /// <summary>Opens a box.</summary>
   public static void set_current(Document save, BattleProject project, long box)
   {
      long count = Storage.sizes(project).count;

      if (box < 0 || box >= Math.Max(1, count))
      {
         throw new DocumentError($"no box {box} ({count} boxes)");
      }

      save.data.put(CURRENT, box == 0 ? null : box);
   }

   /// <summary>What doesn't fit the battle.</summary>
   public static List<string> problems(Document save, BattleProject project)
   {
      (long count, long size) = Storage.sizes(project);
      List<JsonObject> boxed = of(save);
      List<string> found = [];

      if (boxed.Count > 0 && count * size == 0)
      {
         return [$"{boxed.Count} boxed creature(s), but the structure states no storage boxes"];
      }

      HashSet<long> seen = [];
      List<string> species = project.names(SPECIES);

      foreach (JsonObject one in boxed)
      {
         object? slot = one.get(SLOT);

         if (slot is not long place || place < 0 || place >= count * size)
         {
            found.Add($"boxes: slot {JsonText.repr(slot)} (the boxes have {count * size} slots)");
         }
         else if (!seen.Add(place))
         {
            found.Add($"boxes: slot {place} twice");
         }

         if (one.text(SPECIES) is not string name || !species.Contains(name))
         {
            found.Add($"boxes: slot {Checks.shown(slot)}: unknown species {JsonText.repr(one.get(SPECIES))}");
         }

         if (one.get(LEVEL) is not >= 1L)
         {
            found.Add($"boxes: slot {Checks.shown(slot)}: level {JsonText.repr(one.get(LEVEL))}");
         }
      }

      if (current(save) != 0 && (current(save) < 0 || current(save) >= count))
      {
         found.Add($"current box {current(save)} ({count} boxes)");
      }

      return found;
   }

   /// <summary>The records by their places.</summary>
   public static SortedDictionary<long, byte[]> records(Document save, BattleInfo battle)
   {
      SortedDictionary<long, byte[]> made = [];

      foreach (JsonObject one in of(save))
      {
         try
         {
            made[slot_of(one)] = record(battle, one, 1);
         }
         catch (DocumentError error)
         {
            throw new DocumentError($"boxes: slot {slot_of(one)}: {error.Message}");
         }
      }

      return made;
   }

   private static JsonObject find(Document save, long slot)
   {
      return save.data.objects(BOXES).FirstOrDefault(one => slot_of(one) == slot) ??
             throw new DocumentError($"storage slot {slot} is empty");
   }
}
