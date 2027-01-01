using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.TestSaves;

/// <summary>The bag of a test save. Changes work inside <see cref="Document.edit"/>.</summary>
internal static class SaveBag
{
   public const string ITEM = "item";
   public const string COUNT = "count";
   private const string POCKETS = "pockets";
   private const string ITEMS = "items";

   /// <summary>What each pocket holds.</summary>
   public static OrderedDictionary<string, List<JsonObject>> of(Document save)
   {
      return new((save.data.child(POCKETS) ?? []).Where(one => one.Value is JsonArray).Select(
         one => KeyValuePair.Create(one.Key, ((JsonArray)one.Value!).objects().ToList())));
   }

   /// <summary>Puts items into the pocket they belong in.</summary>
   /// <exception cref="DocumentError">There is no room, or no pocket for them.</exception>
   public static void put(Document save, BattleProject project, string item, long count)
   {
      string pocket = Inventory.fields_of(project, item).pocket ??
                      throw new DocumentError($"{Checks.quote(item)} has no pocket (it cannot go into the bag)");

      if (count < 1)
      {
         throw new DocumentError($"a count is 1 or more (got {count})");
      }

      PocketRow row = Pockets.rows(project).Find(one => one.name == pocket) ??
                      throw new DocumentError($"no pocket {Checks.quote(pocket)}");
      JsonArray slots = save.data.child_or_new(POCKETS).array_or_new(pocket);
      JsonObject? slot = slots.objects().FirstOrDefault(one => one.text(ITEM) == item);
      long held = slot?.integer(COUNT, 0) ?? 0;

      if (held + count > row.quantity_max)
      {
         throw new DocumentError($"{pocket} holds at most {row.quantity_max} of one item");
      }

      if (slot is not null)
      {
         slot[COUNT] = held + count;
      }
      else if (slots.Count >= row.capacity)
      {
         throw new DocumentError($"{pocket} is full ({row.capacity} slots)");
      }
      else
      {
         slots.Add(new JsonObject { [ITEM] = item, [COUNT] = count });
      }
   }

   /// <summary>Takes items out; an emptied place is gone.</summary>
   /// <exception cref="DocumentError">The save holds fewer.</exception>
   public static void take(Document save, string item, long count)
   {
      foreach (JsonArray slots in (save.data.child(POCKETS) ?? []).Values.OfType<JsonArray>())
      {
         if (slots.objects().FirstOrDefault(one => one.text(ITEM) == item) is not JsonObject slot)
         {
            continue;
         }

         long left = slot.integer(COUNT, 0) - count;

         if (left < 0)
         {
            throw new DocumentError($"the save holds {slot.integer(COUNT, 0)} {item}");
         }

         if (left == 0)
         {
            slots.Remove(slot);
         }

         slot[COUNT] = left;
         return;
      }

      throw new DocumentError($"the save holds no {Checks.quote(item)}");
   }

   /// <summary>What doesn't fit the battle.</summary>
   public static List<string> problems(Document save, BattleProject project)
   {
      List<string> found = [];
      List<string> items = project.names(ITEMS);
      Dictionary<string, PocketRow> rows = Pockets.rows(project).ToDictionary(one => one.name);

      foreach ((string pocket, List<JsonObject> slots) in of(save))
      {
         if (!rows.TryGetValue(pocket, out PocketRow? row))
         {
            found.Add($"no pocket {Checks.quote(pocket)}");
            continue;
         }

         if (slots.Count > row.capacity)
         {
            found.Add($"{pocket}: {slots.Count} items, {row.capacity} slots");
         }

         foreach (JsonObject slot in slots)
         {
            string? item = slot.text(ITEM);

            if (item is null || !items.Contains(item))
            {
               found.Add($"{pocket}: unknown item {JsonText.repr(slot.get(ITEM))}");
            }
            else if (Inventory.fields_of(project, item).pocket is var home && home != pocket)
            {
               found.Add($"{pocket}: {item} belongs in {home ?? "no pocket"}");
            }

            if (slot.get(COUNT) is not long count || count < 1 || count > row.quantity_max)
            {
               found.Add($"{pocket}: {Checks.shown(slot.get(ITEM))} x{Checks.shown(slot.get(COUNT))} " +
                         $"(1-{row.quantity_max})");
            }
         }
      }

      return found;
   }
}
