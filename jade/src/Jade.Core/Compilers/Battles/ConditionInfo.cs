namespace Jade.Core.Compilers.Battles;

/// <summary>What the logic of a status is written from.</summary>
/// <param name="immune">The types it never affects.</param>
/// <param name="turns">How long it lasts, or 0 and 0.</param>
/// <param name="skip">The odds of losing a turn.</param>
/// <param name="cure">The odds of its end each turn.</param>
/// <param name="thaw_flag">The move flag that ends it.</param>
/// <param name="thaw_type">The type of a hit that ends it.</param>
/// <param name="residual">The damage each turn, of 256.</param>
/// <param name="escalation_cap">How far that damage grows; 0: not at all.</param>
/// <param name="cured_on_switch">Whether it ends when its holder leaves.</param>
internal sealed record StatusTemplate(IReadOnlyList<string> immune, (int low, int high) turns, (int n, int m) skip,
                                      (int n, int m) cure, string? thaw_flag, string? thaw_type, int residual,
                                      int escalation_cap, bool cured_on_switch);

/// <summary>A lasting status.</summary>
internal sealed class StatusInfo : LogicOwner
{
   /// <summary>Its texts; one that is left out is null.</summary>
   public required OrderedDictionary<string, List<int>?> texts { get; init; }

   /// <summary>Its color.</summary>
   public required int color { get; init; }

   /// <summary>What its own logic is written from.</summary>
   public required StatusTemplate template { get; init; }
}

/// <summary>A weather.</summary>
internal sealed class WeatherInfo : LogicOwner
{
   /// <summary>Its texts; one that is left out is null.</summary>
   public required OrderedDictionary<string, List<int>?> texts { get; init; }

   /// <summary>How long it lasts; 0: until another comes.</summary>
   public required int turns { get; init; }

   /// <summary>The damage each turn, of 256.</summary>
   public required int residual { get; init; }

   /// <summary>The types it never hurts.</summary>
   public required IReadOnlyList<string> immune { get; init; }
}

/// <summary>A text of a condition: its own, or one of the battle's messages.</summary>
/// <param name="message">The message's name, or null.</param>
/// <param name="codes">Its own text's codes, or null.</param>
internal sealed record ConditionText(string? message, List<int>? codes);

/// <summary>The odds that a condition works again and again.</summary>
/// <param name="den">What the odds are divided by each time.</param>
/// <param name="cap">How often they are.</param>
/// <param name="kept_by">The flag of the moves that keep the chain.</param>
internal sealed record ChainInfo(int den, int cap, string? kept_by);

/// <summary>Something that lasts while a creature is out, or on a side, or on the whole field.</summary>
internal abstract class ConditionInfo : LogicOwner
{
   /// <summary>Its texts by moment.</summary>
   public required OrderedDictionary<string, ConditionText> texts { get; init; }
}

/// <summary>A condition of a creature that is out.</summary>
internal sealed class VolatileInfo : ConditionInfo
{
   /// <summary>The number of its counter, or none.</summary>
   public required int counter { get; init; }

   /// <summary>The number of its word, or none.</summary>
   public required int word { get; init; }

   /// <summary>The number of the place for who caused it, or none.</summary>
   public required int source { get; init; }

   /// <summary>Its flags.</summary>
   public required int flags { get; init; }

   /// <summary>How long it lasts, when that is drawn.</summary>
   public required (int low, int high)? rolled { get; init; }

   /// <summary>Whether its turns count before a move, not at the end of the turn.</summary>
   public required bool counts_before_move { get; init; }

   /// <summary>The odds of losing a turn.</summary>
   public required (int n, int m)? skip { get; init; }

   /// <summary>Its chain.</summary>
   public required ChainInfo? chain { get; init; }
}

/// <summary>A condition of a side.</summary>
internal sealed class SideConditionInfo : ConditionInfo
{
   /// <summary>How long it lasts; 0: until it is taken off.</summary>
   public required int turns { get; init; }

   /// <summary>How often it stacks.</summary>
   public required int layers { get; init; }
}

/// <summary>A condition of the whole field.</summary>
internal sealed class FieldConditionInfo : ConditionInfo
{
   /// <summary>How long it lasts; 0: until it is taken off.</summary>
   public required int turns { get; init; }
}
