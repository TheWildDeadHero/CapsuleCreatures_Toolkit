using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A pocket of the bag as lists show it.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">What the player reads.</param>
/// <param name="capacity">Its slots.</param>
/// <param name="quantity_max">The most of one item in a slot.</param>
/// <param name="sort">How it is sorted.</param>
/// <param name="first">Its first slot in the bag.</param>
/// <param name="items">How many items belong in it.</param>
internal sealed record PocketRow(string name, string label, long capacity, long quantity_max, string sort, long first,
                                 int items);

/// <summary>The pockets of the player's bag.</summary>
internal static class Pockets
{
   /// <summary>The structure's key.</summary>
   public const string KEY = "pockets";

   /// <summary>The most of one item in a slot.</summary>
   public const string QUANTITY = "quantity_max";

   /// <summary>How many slots a pocket has.</summary>
   public const string CAPACITY = "capacity";

   /// <summary>How a pocket is sorted.</summary>
   public const string SORT = "sort";

   /// <summary>What the player reads.</summary>
   public const string LABEL = "label";

   private const long NEW_CAPACITY = 20;
   private const string POCKET = "pocket";

   /// <summary>The highest number of one item in a slot.</summary>
   public const long MOST = 65535;

   /// <summary>The names of the pockets.</summary>
   public static List<string> names(BattleProject project) => project.structure.data.names(KEY);

   /// <summary>The pockets as lists show them.</summary>
   public static List<PocketRow> rows(BattleProject project)
   {
      List<PocketRow> rows = [];
      long first = 0;

      foreach (JsonObject one in project.structure.data.objects(KEY).Where(one => one.text(Given.NAME) is not null))
      {
         string name = one.text(Given.NAME)!;
         long capacity = one.get(CAPACITY) as long? ?? 0;
         rows.Add(new PocketRow(name, StructureWords.shown(one.get(LABEL, name)), capacity,
                                one.get(QUANTITY) as long? ?? InventoryCompiler.DEFAULT_QUANTITY_MAX,
                                one.text(SORT) ?? InventoryCompiler.SORT_RULES[0], first, users(project, name).Count));
         first += capacity;
      }

      return rows;
   }

   /// <summary>The items of a pocket.</summary>
   public static List<string> users(BattleProject project, string name)
   {
      return project.battle.data.objects(BattleKinds.ITEMS).Where(one => one.text(POCKET) == name)
                    .Select(one => one.text(Given.NAME) ?? "").ToList();
   }

   /// <summary>Adds a pocket.</summary>
   public static void add(BattleProject project, string name, string? label = null, long capacity = NEW_CAPACITY,
                          int? at = null)
   {
      name = check_name(project, name);
      int most = Targets.least(project.targets(), one => one.max_pockets);

      if (names(project).Count >= most)
      {
         throw new DocumentError($"at most {most} pockets (the engine's limit on every target)");
      }

      JsonObject entry = new() { [Given.NAME] = name };
      entry.put(LABEL, label == name ? null : label);
      entry[CAPACITY] = capacity;
      change(project, () => project.structure.data.array_or_new(KEY).insert(entry, at));
   }

   /// <summary>Removes a pocket that holds nothing.</summary>
   public static void remove(BattleProject project, string name)
   {
      JsonObject one = entry(project, name);

      if (users(project, name) is { Count: > 0 } held)
      {
         throw new DocumentError($"pocket {JsonText.repr(name)} holds {string.Join(", ", held)}: move them to " +
                                 $"another pocket first");
      }

      change(project, () => project.structure.data.array(KEY)!.take(one));
   }

   /// <summary>Renames a pocket; its items follow.</summary>
   public static void rename(BattleProject project, string old, string name)
   {
      JsonObject one = entry(project, old);
      name = check_name(project, name, old);

      if (name != old)
      {
         change(project, () =>
         {
            put_items(project, old, name);
            one[Given.NAME] = name;
         });
      }
   }

   /// <summary>Moves a pocket up or down.</summary>
   public static void move(BattleProject project, string name, int by)
   {
      JsonObject one = entry(project, name);
      int to = names(project).IndexOf(name) + by;

      if (to >= 0 && to < names(project).Count)
      {
         change(project, () => project.structure.data.array(KEY)!.move(one, by));
      }
   }

   /// <summary>Changes a pocket.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="name">The pocket.</param>
   /// <param name="field">The label, the capacity, the quantity or the order.</param>
   /// <param name="value">What it gets.</param>
   public static void set(BattleProject project, string name, string field, object value)
   {
      JsonObject one = entry(project, name);

      if (field == SORT && !InventoryCompiler.SORT_RULES.Contains(value))
      {
         throw new DocumentError($"sort: one of {string.Join(", ", InventoryCompiler.SORT_RULES)} " +
                                 $"(got {JsonText.repr(value)})");
      }

      object? usual = field switch
      {
         LABEL => name,
         QUANTITY => (long)InventoryCompiler.DEFAULT_QUANTITY_MAX,
         SORT => InventoryCompiler.SORT_RULES[0],
         _ => null,
      };
      change(project, () => one.put(field, Equals(value, usual) ? null : value));
   }

   /// <summary>Moves a pocket's items to another, or out of all.</summary>
   public static void move_items(BattleProject project, string from, string? to)
   {
      entry(project, from);

      if (to is not null)
      {
         entry(project, to);
      }

      change(project, () => put_items(project, from, to));
   }

   /// <summary>How much of the bag the pockets take.</summary>
   public static (string text, bool is_over) budget(BattleProject project)
   {
      List<string> targets = project.targets();
      int count = names(project).Count;
      long slots = rows(project).Sum(one => one.capacity);
      int most = Targets.least(targets, one => one.max_pockets);
      int room = Targets.least(targets, one => one.max_bag_slots);
      return ($"{count}/{most} pockets, {slots}/{room} bag slots ({string.Join(", ", targets)})",
              count > most || slots > room);
   }

   private static void put_items(BattleProject project, string from, string? to)
   {
      foreach (JsonObject item in project.battle.data.objects(BattleKinds.ITEMS).Where(one => one.text(POCKET) == from))
      {
         item.put(POCKET, to);
      }
   }

   private static JsonObject entry(BattleProject project, string name)
   {
      return project.structure.data.named(KEY, name) ?? throw new DocumentError(
         $"no pocket {JsonText.repr(name)} (pockets: {NamedList.or_none(names(project))})");
   }

   private static string check_name(BattleProject project, string name, string? current = null)
   {
      if (!Checks.is_identifier(name.Trim()))
      {
         throw new DocumentError($"a pocket's name is a lower-case identifier (got {JsonText.repr(name)})");
      }

      name = name.Trim();
      return name == current || !names(project).Contains(name) ? name
         : throw new DocumentError($"there is already a pocket {JsonText.repr(name)}");
   }

   private static void change(BattleProject project, Action change) => project.guarded(change, () => compile(project));

   private static void compile(BattleProject project)
   {
      foreach (string target in project.targets())
      {
         InventoryCompiler.compile_pockets(Manifests.strip(project.structure.data.get(KEY)), PlatformLimits.of(target),
                                           "structure", project.texts());
      }
   }
}
