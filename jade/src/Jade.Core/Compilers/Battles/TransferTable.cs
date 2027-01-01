using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>How a creature's record is carried over to another game: the keys of its stats and custom roles.</summary>
internal sealed class TransferTable
{
   /// <summary>The name that gives the role that marks an egg its key, in every game.</summary>
   public const string EGG_ROLE = "egg";

   /// <summary>The record's layout.</summary>
   public required RecordLayout layout { get; init; }

   /// <summary>The stats' names.</summary>
   public required IReadOnlyList<string> stat_names { get; init; }

   /// <summary>The stats' keys as the structure states them.</summary>
   public required IReadOnlyList<string> stat_transfers { get; init; }

   /// <summary>The stats' keys as numbers.</summary>
   public required IReadOnlyList<uint> stat_keys { get; init; }

   /// <summary>The custom roles' keys as numbers.</summary>
   public required IReadOnlyList<uint> custom_keys { get; set; }

   /// <summary>What each stat the other game lacks gets, role by role.</summary>
   public required IReadOnlyList<IReadOnlyList<int>> stat_defaults { get; init; }

   /// <summary>The stats' places in the order of their keys.</summary>
   public IReadOnlyList<int> stat_order => order_of(stat_keys);

   /// <summary>The custom roles' places in the order of their keys.</summary>
   public IReadOnlyList<int> custom_order => order_of(custom_keys);

   /// <summary>A hash of the layout and the stats' keys.</summary>
   public uint hash => LayoutCompiler.hash_of([layout.hash, .. stat_keys]);

   /// <summary>Makes a layout's table.</summary>
   /// <param name="layout">The layout.</param>
   /// <param name="stats">The stats' names and keys.</param>
   /// <param name="where">The structure's file.</param>
   public static TransferTable compile(RecordLayout layout, IReadOnlyList<(string name, string transfer)> stats,
                                       string where)
   {
      if (stats.Count != layout.stat_count)
      {
         throw new ManifestError($"{where}: {stats.Count} stats, the layout was compiled for {layout.stat_count}");
      }

      List<string> names = stats.Select(stat => stat.name).ToList();
      List<string> transfers = stats.Select(stat => stat.transfer).ToList();
      LayoutCompiler.check_key_collisions(transfers, LayoutCompiler.stat_key, "stat transfer keys", $"{where}: stats");
      List<string> unknown = layout.transfer_defaults.Keys.Except(names).Order(Text.PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: monster_layout.transfer_defaults names no stat: " +
                                 $"{string.Join(", ", unknown)} (stats: {string.Join(", ", names)})");
      }

      return new TransferTable
      {
         layout = layout, stat_names = names, stat_transfers = transfers,
         stat_keys = transfers.Select(LayoutCompiler.stat_key).ToList(),
         custom_keys = layout.custom.Select(role => role.transfer_key).ToList(),
         stat_defaults = names.Select(name => (IReadOnlyList<int>)RecordLayout.PER_STAT_ROLES.Select(
            role => layout.transfer_defaults.GetValueOrDefault(name)?.GetValueOrDefault(role) ?? 0).ToList()).ToList(),
      };
   }

   /// <summary>Gives the role that marks an egg the key all games share.</summary>
   /// <param name="role">The role's name.</param>
   public void mark_egg_role(string role)
   {
      custom_keys = layout.custom.Select(one => one.name == role ? LayoutCompiler.role_key(EGG_ROLE) : one.transfer_key)
                          .ToList();
   }

   private static List<int> order_of(IReadOnlyList<uint> keys)
   {
      return Enumerable.Range(0, keys.Count).OrderBy(i => keys[i]).ToList();
   }
}
