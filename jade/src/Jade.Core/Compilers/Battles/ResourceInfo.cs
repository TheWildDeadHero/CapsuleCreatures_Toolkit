using Jade.Core.Compilers.Rulesets;

namespace Jade.Core.Compilers.Battles;

/// <summary>A pool that moves are paid from: hit points, another pool of a creature or uses of a move.</summary>
internal sealed record ResourceInfo
{
   /// <summary>The scopes, by number.</summary>
   public static readonly IReadOnlyList<string> SCOPES = ["battler", MOVE];

   /// <summary>What an empty pool does, by number.</summary>
   public static readonly IReadOnlyList<string> EMPTY_RULES = ["none", FAINT];

   /// <summary>The scope of a pool each move has.</summary>
   public const string MOVE = "move";

   /// <summary>The rule of the pool that is the hit points.</summary>
   public const string FAINT = "faint";

   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>The codes of its label.</summary>
   public required List<int> label { get; init; }

   /// <summary>Whether each move has one, not each creature.</summary>
   public required bool of_moves { get; init; }

   /// <summary>Whether a creature faints when it is empty.</summary>
   public required bool faints { get; init; }

   /// <summary>The stat that is its maximum.</summary>
   public int stat { get; init; } = Checks.NONE8;

   /// <summary>The move field that holds its base.</summary>
   public string? base_field { get; init; }

   /// <summary>The formula of its maximum.</summary>
   public string? max { get; init; }

   /// <summary>The role that counts its raises.</summary>
   public int raises { get; init; } = Checks.NONE8;

   /// <summary>That role's name.</summary>
   public string? raises_name { get; init; }

   /// <summary>The role that keeps it between battles.</summary>
   public int persist { get; init; } = Checks.NONE8;

   /// <summary>That role's name.</summary>
   public string? persist_name { get; init; }

   /// <summary>What comes back each turn.</summary>
   public int regen { get; init; }

   /// <summary>The formula of what comes back each turn.</summary>
   public string? regen_formula { get; init; }

   /// <summary>Its place among the pools of its scope; the hit points have none.</summary>
   public int slot { get; init; } = Checks.NONE8;

   /// <summary>The number of its scope.</summary>
   public int scope => of_moves ? 1 : 0;

   /// <summary>The name of its scope.</summary>
   public string scope_name => SCOPES[scope];

   /// <summary>The most its storage holds.</summary>
   public long storage_max => of_moves ? Checks.U8_MAX : Checks.U16_MAX;
}

/// <summary>What a move takes from a pool.</summary>
/// <param name="resource">The pool's number.</param>
/// <param name="amount">The amount.</param>
/// <param name="formula">Or the formula that says it.</param>
internal sealed record MoveCost(int resource, int amount, string? formula);
