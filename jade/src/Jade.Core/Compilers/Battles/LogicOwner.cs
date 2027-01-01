namespace Jade.Core.Compilers.Battles;

/// <summary>Something logic belongs to: a move, a passive, an item, a status, a weather or a condition.</summary>
internal abstract class LogicOwner
{
   /// <summary>The codes of its name.</summary>
   public required List<int> name { get; init; }

   /// <summary>Its name in the manifest.</summary>
   public required string source_name { get; init; }

   /// <summary>Tags the manifest gives it.</summary>
   public IReadOnlyList<string> tags { get; init; } = [];

   /// <summary>Its first point handler.</summary>
   public int first_handler { get; set; }

   /// <summary>The number of its point handlers.</summary>
   public int handler_count { get; set; }

   /// <summary>The points it handles, a bit each.</summary>
   public int point_mask { get; set; }

   /// <summary>Its number among the owners of logic.</summary>
   public int owner { get; set; }
}

/// <summary>Something that can be called upon when a hook or a point runs: a hook, or a rule handler.</summary>
/// <param name="hook">The hook's number, or a point's after the hooks'.</param>
/// <param name="count">Always 0 for points.</param>
/// <param name="first">The point handler's number.</param>
internal readonly record struct HandlerRef(int hook, int count, int first);
