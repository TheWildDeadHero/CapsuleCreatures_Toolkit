namespace Jade.Core.Compilers.Battles;

/// <summary>A place for a passive a species has.</summary>
/// <param name="name">Its name.</param>
/// <param name="rolled">Whether a new creature may draw it.</param>
internal sealed record PassiveSlot(string name, bool rolled);

/// <summary>A number every species has.</summary>
/// <param name="name">Its name.</param>
/// <param name="width">Its bits.</param>
/// <param name="values">Names of its values, from 0 on.</param>
/// <param name="usual">The value where nothing is said.</param>
internal sealed record SpeciesField(string name, int width, IReadOnlyList<string> values, int usual)
{
   /// <summary>Its highest value.</summary>
   public int max => (int)((1L << width) - 1);
}

/// <summary>What the opponents' choice of moves knows about a move's logic.</summary>
/// <param name="amount">The hit points it takes.</param>
/// <param name="levels">How often it takes the user's level.</param>
/// <param name="share">The share of the target's hit points it takes, of 256.</param>
internal sealed record DamageHints(long amount, int levels, int share);

/// <summary>A move.</summary>
internal sealed class MoveInfo : LogicOwner
{
   /// <summary>Whether it runs the damage pipeline.</summary>
   public required bool formula { get; init; }

   /// <summary>The number of its type.</summary>
   public required int type { get; init; }

   /// <summary>The number of its category.</summary>
   public required int category { get; init; }

   /// <summary>Its power.</summary>
   public required int power { get; init; }

   /// <summary>Its accuracy; 0: it always hits.</summary>
   public required int accuracy { get; init; }

   /// <summary>The bases of its own pools.</summary>
   public required IReadOnlyList<int> bases { get; init; }

   /// <summary>What it costs.</summary>
   public required IReadOnlyList<MoveCost> cost { get; init; }

   /// <summary>Its bracket.</summary>
   public required int priority { get; init; }

   /// <summary>The number of what it is aimed at.</summary>
   public required int target { get; init; }

   /// <summary>Its flags, a bit each.</summary>
   public required int flags { get; init; }

   /// <summary>What it adds to the critical hit stage.</summary>
   public required int crit_stage { get; init; }

   /// <summary>How many statuses it inflicts.</summary>
   public required int statuses { get; init; }

   /// <summary>What is known about its fixed damage.</summary>
   public required DamageHints hints { get; init; }
}

/// <summary>A passive or an item, for its logic.</summary>
internal sealed class HolderInfo : LogicOwner
{
   /// <summary>Whether its name is shown when it acts.</summary>
   public required bool announce { get; init; }
}

/// <summary>A species.</summary>
internal sealed class SpeciesInfo
{
   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>The name's codes.</summary>
   public required List<int> text { get; init; }

   /// <summary>Its asset key.</summary>
   public required uint key { get; init; }

   /// <summary>The numbers of the moves it can be taught, or null when it says nothing.</summary>
   public required List<int>? teachable { get; init; }

   /// <summary>The key of its front picture.</summary>
   public required uint front { get; init; }

   /// <summary>The key of its back picture.</summary>
   public required uint back { get; init; }

   /// <summary>Its base stats.</summary>
   public required List<int> base_stats { get; init; }

   /// <summary>The numbers of its types, filled up with none.</summary>
   public required List<int> types { get; init; }

   /// <summary>The passive of each slot.</summary>
   public required List<int> passives { get; init; }

   /// <summary>The number of its growth curve.</summary>
   public required int growth { get; init; }

   /// <summary>The experience it gives.</summary>
   public required int exp_yield { get; init; }

   /// <summary>The moves it learns, in the order of their levels.</summary>
   public required List<(int level, int move)> learnset { get; init; }

   /// <summary>The values of the species fields.</summary>
   public required OrderedDictionary<string, int> fields { get; init; }
}

/// <summary>A creature of a party.</summary>
/// <param name="species">The species' number.</param>
/// <param name="item">The held item's number, or none.</param>
/// <param name="moves">The moves' numbers, filled up with none.</param>
/// <param name="level">Its level.</param>
/// <param name="passive">The number of its passive slot.</param>
/// <param name="genes">Its genes, the same for every stat.</param>
/// <param name="trait">The number of its trait.</param>
internal sealed record MemberInfo(int species, int item, IReadOnlyList<int> moves, int level, int passive, int genes,
                                  int trait);

/// <summary>A party of an opponent.</summary>
internal sealed class PartyInfo
{
   /// <summary>The flag of a battle that can't be left.</summary>
   public const int NO_ESCAPE = 2;

   /// <summary>The codes of its name.</summary>
   public required List<int> name { get; init; }

   /// <summary>Its creatures.</summary>
   public required IReadOnlyList<MemberInfo> members { get; init; }

   /// <summary>The numbers of its presenters, filled up with none.</summary>
   public required IReadOnlyList<int> presenters { get; init; }

   /// <summary>The money it gives.</summary>
   public required int reward { get; init; }

   /// <summary>The number of its AI profile.</summary>
   public required int profile { get; init; }

   /// <summary>Its rank.</summary>
   public required int rank { get; init; }

   /// <summary>Its flags.</summary>
   public required int flags { get; init; }

   /// <summary>The numbers of the items it uses, filled up with 0.</summary>
   public required IReadOnlyList<int> items { get; init; }

   /// <summary>Those items' names.</summary>
   public required IReadOnlyList<object?> item_names { get; init; }
}
