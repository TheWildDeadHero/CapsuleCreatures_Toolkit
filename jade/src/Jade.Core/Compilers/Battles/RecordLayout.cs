using Jade.Core.Json;

namespace Jade.Core.Compilers.Battles;

/// <summary>What decides how many elements a role of the engine has.</summary>
internal enum CountRule
{
   /// <summary>Always one.</summary>
   One,

   /// <summary>One per stat.</summary>
   Stat,

   /// <summary>One per move slot.</summary>
   Move,

   /// <summary>The layout chooses.</summary>
   Chosen,

   /// <summary>A role the engine had once; a layout may hold it as a custom one.</summary>
   Retired,
}

/// <summary>A role the engine knows.</summary>
/// <param name="name">Its name.</param>
/// <param name="width">Its usual number of bits.</param>
/// <param name="count">Its usual number of elements.</param>
/// <param name="rule">What decides that number.</param>
/// <param name="max_width">Most bits, or null when the width is fixed.</param>
/// <param name="max_count">Most elements, or null when the count is fixed.</param>
internal sealed record EngineRole(string name, int width, int count, CountRule rule, int? max_width = null,
                                  int? max_count = null);

/// <summary>A role the game adds.</summary>
internal sealed record CustomRole
{
   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>Its number.</summary>
   public int id { get; init; }

   /// <summary>Its first bit in the record, or null for one computed on read.</summary>
   public int? offset { get; init; }

   /// <summary>Its bits per element.</summary>
   public required int width { get; init; }

   /// <summary>Its elements.</summary>
   public required int count { get; init; }

   /// <summary>Its value in a new record.</summary>
   public required long default_value { get; init; }

   /// <summary>A hash of its name.</summary>
   public uint name_hash => LayoutCompiler.name_hash(name);

   /// <summary>The key that finds it in a record of another game.</summary>
   public uint transfer_key => LayoutCompiler.role_key(name);
}

/// <summary>Where a role is in the record.</summary>
/// <param name="id">Its number.</param>
/// <param name="width">Its bits per element.</param>
/// <param name="count">Its elements.</param>
internal readonly record struct RoleShape(int id, int width, int count);

/// <summary>How a creature's record holds its roles.</summary>
internal sealed record RecordLayout
{
   /// <summary>The offset of a role the record does not hold.</summary>
   public const int ABSENT = 0xFFFF;

   /// <summary>The first custom role's number.</summary>
   public const int FIRST_CUSTOM = 0x80;

   /// <summary>The engine's roles, by number.</summary>
   public static readonly IReadOnlyList<EngineRole> ROLES =
   [
      new("species_key", 32, 1, CountRule.One), new("seed", 32, 1, CountRule.One, 32),
      new("owner_id", 16, 1, CountRule.One, 32), new("owner_secret", 16, 1, CountRule.Retired),
      new("experience", 24, 1, CountRule.One, 32), new("level", 8, 1, CountRule.One, 8),
      new("moves", 16, 4, CountRule.Move, 16), new("pp", 7, 4, CountRule.Move, 8),
      new("pp_ups", 2, 4, CountRule.Move, 8), new("stat_genes", 5, 6, CountRule.Stat, 8),
      new("stat_training", 8, 6, CountRule.Stat, 8), new("stat_awaken", 8, 6, CountRule.Stat, 8),
      new("trait", 5, 1, CountRule.One, 8), new("passive_selector", 4, 1, CountRule.One, 8),
      new("held_item", 16, 1, CountRule.One, 16), new("current_hp", 16, 1, CountRule.One, 16),
      new("primary_status", 8, 1, CountRule.One), new("friendship", 8, 1, CountRule.Retired),
      new("form", 8, 1, CountRule.Retired), new("nicknamed", 1, 1, CountRule.Retired),
      new("nickname", 8, 12, CountRule.Chosen, null, 12), new("owner_name", 8, 12, CountRule.Retired),
      new("capture_device", 32, 1, CountRule.Retired), new("text_language", 8, 1, CountRule.One, 8),
   ];

   /// <summary>The names of the engine's roles, by number.</summary>
   public static readonly IReadOnlyList<string> ROLE_NAMES = ROLES.Select(role => role.name).ToList();

   /// <summary>The roles with an element per stat.</summary>
   public static readonly IReadOnlyList<string> PER_STAT_ROLES = names_with(CountRule.Stat);

   /// <summary>The roles the engine had once.</summary>
   public static readonly IReadOnlyList<string> RETIRED_ROLES = names_with(CountRule.Retired);

   /// <summary>Each engine role's first bit, or <see cref="ABSENT"/>.</summary>
   public required IReadOnlyList<int> offsets { get; init; }

   /// <summary>Each engine role's bits per element.</summary>
   public required IReadOnlyList<int> widths { get; init; }

   /// <summary>Each engine role's elements.</summary>
   public required IReadOnlyList<int> counts { get; init; }

   /// <summary>The custom roles the record holds.</summary>
   public required IReadOnlyList<CustomRole> custom { get; init; }

   /// <summary>The custom roles that are computed on read.</summary>
   public required IReadOnlyList<CustomRole> unstored { get; init; }

   /// <summary>Every role in the order of the record, the ones computed on read last, with its number.</summary>
   public required OrderedDictionary<string, int> ids { get; init; }

   /// <summary>The roles the record holds, in order.</summary>
   public required IReadOnlyList<string> roles { get; init; }

   /// <summary>The record's size.</summary>
   public required int bytes { get; init; }

   /// <summary>The bits the roles take.</summary>
   public required int bits { get; init; }

   /// <summary>A hash of everything a saved game depends on.</summary>
   public required uint hash { get; init; }

   /// <summary>A hash of the record alone.</summary>
   public required uint record_hash { get; init; }

   /// <summary>Stats per creature.</summary>
   public required int stat_count { get; init; }

   /// <summary>Moves a creature knows at most.</summary>
   public required int move_slots { get; init; }

   /// <summary>Creatures of a party.</summary>
   public required int party_size { get; init; }

   /// <summary>Bits of the status in its role.</summary>
   public required int status_bits { get; init; }

   /// <summary>What a stat the other game doesn't have gets in a transfer: stat, role, value.</summary>
   public required OrderedDictionary<string, OrderedDictionary<string, int>> transfer_defaults { get; init; }

   /// <summary>The size of the part a creature in a storage box keeps.</summary>
   public required int box_bytes { get; init; }

   /// <summary>The roles only a party member has.</summary>
   public required IReadOnlyList<string> party_roles { get; init; }

   /// <summary>The custom roles, those computed on read last.</summary>
   public IEnumerable<CustomRole> every_custom => custom.Concat(unstored);

   /// <summary>A role the record holds, or null.</summary>
   public RoleShape? find(string name)
   {
      if (custom.FirstOrDefault(role => role.name == name) is CustomRole own)
      {
         return new RoleShape(own.id, own.width, own.count);
      }

      int id = number_of(name);
      return id >= 0 && offsets[id] != ABSENT ? new RoleShape(id, widths[id], counts[id]) : null;
   }

   /// <summary>A role computed on read, or null.</summary>
   public RoleShape? find_unstored(string name)
   {
      return unstored.FirstOrDefault(role => role.name == name) is CustomRole own
         ? new RoleShape(own.id, own.width, own.count)
         : null;
   }

   /// <summary>The highest value of a role of the engine or the layout.</summary>
   public long highest_value(string name)
   {
      int width = (find_unstored(name) ?? find(name))?.width ?? widths[number_of(name)];
      return (1L << width) - 1;
   }

   /// <summary>The number of an engine role, or -1.</summary>
   public static int number_of(string name) => Checks.position(ROLE_NAMES, name);

   private static List<string> names_with(CountRule rule)
   {
      return ROLES.Where(role => role.rule == rule).Select(role => role.name).ToList();
   }
}
