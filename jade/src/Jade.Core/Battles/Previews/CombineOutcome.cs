namespace Jade.Core.Battles.Previews;

/// <summary>A result a combination can have.</summary>
/// <param name="rule">The rule it comes from.</param>
/// <param name="species">The species, or null for one drawn from a group.</param>
/// <param name="group">The group it is drawn from, or null.</param>
/// <param name="level">The level it gets.</param>
/// <param name="fee">What it costs.</param>
/// <param name="weight">Its weight against the other results.</param>
/// <param name="by_chance">Whether its rule only holds by chance.</param>
internal sealed record CombineOption(int rule, string? species, int? group, long level, long fee, long weight,
                                     bool by_chance)
{
   /// <summary>The group's name, or null.</summary>
   public string? group_name { get; init; }
}

/// <summary>An entry of a list that a result can take over.</summary>
/// <param name="value">The value.</param>
/// <param name="name">Its name.</param>
/// <param name="amount">How much of it.</param>
internal sealed record PassedEntry(long value, string name, long amount);

/// <summary>What a result can take over in one of its lists.</summary>
/// <param name="role">The list's role.</param>
/// <param name="limit">How many entries it takes.</param>
/// <param name="chooser">Who picks them.</param>
/// <param name="entries">The candidates.</param>
internal sealed record PassedList(string role, int limit, string chooser, IReadOnlyList<PassedEntry> entries);

/// <summary>What a combination method makes of its inputs.</summary>
internal sealed record CombineOutcome
{
   /// <summary>The status of a combination that works.</summary>
   public const string OK = "ok";

   /// <summary>"ok", or why it is refused.</summary>
   public string status { get; init; } = OK;

   /// <summary>The input that is refused, or null.</summary>
   public int? slot { get; init; }

   /// <summary>How many of each item it takes; 0 for creatures.</summary>
   public IReadOnlyList<long> quantities { get; init; } = [];

   /// <summary>The rule that gives the result, or null.</summary>
   public int? rule { get; init; }

   /// <summary>The species that comes out, or null.</summary>
   public string? species { get; init; }

   /// <summary>The group a species is drawn from, or null.</summary>
   public int? group { get; init; }

   /// <summary>The group's name, or null.</summary>
   public string? group_name { get; init; }

   /// <summary>The level the result gets.</summary>
   public long level { get; init; }

   /// <summary>The odds of the method.</summary>
   public long odds { get; init; }

   /// <summary>What it costs.</summary>
   public long fee { get; init; }

   /// <summary>Whether a rule that only holds by chance can change the result.</summary>
   public bool by_chance { get; init; }

   /// <summary>The rules that only hold by chance.</summary>
   public IReadOnlyList<int> chances { get; init; } = [];

   /// <summary>The results that are offered.</summary>
   public IReadOnlyList<CombineOption> options { get; init; } = [];

   /// <summary>Who picks among the results.</summary>
   public string chooser { get; init; } = "";

   /// <summary>The moves the result can take over.</summary>
   public IReadOnlyList<string> moves { get; init; } = [];

   /// <summary>The lists the result can take over.</summary>
   public IReadOnlyList<PassedList> lists { get; init; } = [];
}
