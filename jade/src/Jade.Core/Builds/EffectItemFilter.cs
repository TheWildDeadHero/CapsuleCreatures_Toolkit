namespace Jade.Core.Builds;

/// <summary>Which items of the battle logic a list shows: the engine has some 200.</summary>
internal sealed record EffectItemFilter
{
   private const string USED = "used";
   private const string UNUSED = "unused";
   private const string EXCLUDED = "excluded";
   private const string SUGGESTED = "suggested";

   /// <summary>The states an item can have, and what they are called.</summary>
   public static IReadOnlyList<(string state, string title)> states { get; } =
      [(USED, "Used"), (UNUSED, "Not used"), (EXCLUDED, "Excluded"), (SUGGESTED, "Can be excluded")];

   /// <summary>A part of the name, in any case; empty for any.</summary>
   public string text { get; init; } = "";

   /// <summary>What the item is, or null for any.</summary>
   public string? kind { get; init; }

   /// <summary>One of <see cref="states"/>, or null for any.</summary>
   public string? state { get; init; }

   /// <summary>The items it keeps, in their order.</summary>
   /// <param name="items">The items.</param>
   /// <param name="is_excluded">Whether the game's manifest leaves one out.</param>
   public List<ItemUsage> kept(IEnumerable<ItemUsage> items, Func<ItemUsage, bool> is_excluded)
   {
      return items.Where(item => item.name.Contains(text.Trim(), StringComparison.OrdinalIgnoreCase) &&
                                 (kind is null || ExclusionManifest.kind_of(item) == kind) &&
                                 has_state(item, is_excluded(item))).ToList();
   }

   private bool has_state(ItemUsage item, bool is_excluded)
   {
      return state switch
      {
         null => true,
         EXCLUDED => is_excluded,
         USED => !is_excluded && item.uses > 0,
         UNUSED => !is_excluded && item.uses == 0,
         _ => !is_excluded && item.uses == 0 && item.is_suggested,
      };
   }
}
