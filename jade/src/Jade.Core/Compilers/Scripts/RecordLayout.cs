using System.Text;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>A role of a creature's record.</summary>
/// <param name="id">Its number in the engine.</param>
/// <param name="width">The bits of each element.</param>
/// <param name="count">How many elements it has.</param>
internal sealed record RecordRole(int id, int width, int count);

/// <summary>What a creature's record holds, as scripts see it.</summary>
/// <param name="roles">The roles by name.</param>
/// <param name="party_size">How many creatures a party holds.</param>
internal sealed record RecordLayout(IReadOnlyDictionary<string, RecordRole> roles, int party_size)
{
   /// <summary>The number of the first role of a game's own.</summary>
   public const int FIRST_CUSTOM = 0x80;

   /// <summary>How many roles of its own a game may have.</summary>
   public const int MAX_CUSTOM = 32;

   private const string SCHEMA = "capsule.record-layout/1";
   private const int DEFAULT_STATS = 6;
   private const int MAX_STATS = 32;
   private const int DEFAULT_MOVES = 4;
   private const int MAX_MOVES = 8;
   private const int DEFAULT_PARTY = 6;
   private const int MAX_PARTY = 8;
   private const int MAX_RECORD_BYTES = 256;
   private const int MAX_WIDTH = 32;
   private const int MAX_STATUS_BITS = 6;
   private const int BYTE = 8;
   private const int WORD = 32;
   private const uint HASH_BASIS = 0x811C9DC5;
   private const uint HASH_PRIME = 0x01000193;

   private static readonly Role[] registry =
   [
      new("species_key", 32, 1, Count.One), new("seed", 32, 1, Count.One, 32), new("owner_id", 16, 1, Count.One, 32),
      new("owner_secret", 16, 1, Count.Retired), new("experience", 24, 1, Count.One, 32),
      new("level", 8, 1, Count.One, 8), new("moves", 16, DEFAULT_MOVES, Count.Move, 16),
      new("pp", 7, DEFAULT_MOVES, Count.Move, 8), new("pp_ups", 2, DEFAULT_MOVES, Count.Move, 8),
      new("stat_genes", 5, DEFAULT_STATS, Count.Stat, 8), new("stat_training", 8, DEFAULT_STATS, Count.Stat, 8),
      new("stat_awaken", 8, DEFAULT_STATS, Count.Stat, 8), new("trait", 5, 1, Count.One, 8),
      new("passive_selector", 4, 1, Count.One, 8), new("held_item", 16, 1, Count.One, 16),
      new("current_hp", 16, 1, Count.One, 16), new("primary_status", 8, 1, Count.One),
      new("friendship", 8, 1, Count.Retired), new("form", 8, 1, Count.Retired),
      new("nicknamed", 1, 1, Count.Retired), new("nickname", 8, 12, Count.Chosen),
      new("owner_name", 8, 12, Count.Retired), new("capture_device", 32, 1, Count.Retired),
      new("text_language", 8, 1, Count.One, 8),
   ];

   private static readonly string[] required = ["species_key", "level", "experience", "moves", "primary_status"];

   /// <summary>The engine's own roles: what a game without a battle can name.</summary>
   public static RecordLayout engine { get; } = new(
      registry.Index().Where(r => r.Item.rule != Count.Retired)
              .ToDictionary(r => r.Item.name, r => new RecordRole(r.Index, r.Item.width, r.Item.count)), DEFAULT_PARTY);

   private enum Count
   {
      One,
      Stat,
      Move,
      Chosen,
      Retired,
   }

   /// <summary>The record of a battle.</summary>
   /// <exception cref="ManifestError">The layout breaks a rule.</exception>
   public static RecordLayout of(BattleManifest battle)
   {
      return new Reader(battle.data.array("stats")?.Count ?? DEFAULT_STATS)
         .read(battle.data.get("monster_layout"), $"{battle.structure_name}: monster_layout");
   }

   /// <summary>The record of a game without battle data, from a file of its own.</summary>
   /// <param name="path">The file, as messages name it.</param>
   /// <exception cref="ManifestError">The file cannot be read or breaks a rule.</exception>
   public static RecordLayout load(string path)
   {
      object? given;

      try
      {
         given = ManifestFiles.json(path);
      }
      catch (UnreadableFile e)
      {
         throw new ManifestError($"{path}: {e.Message}");
      }

      JsonObject file = BattleManifest.check_keys(given, ["schema", "editor", "stats", "monster_layout"], path);

      if (file.text("schema") != SCHEMA)
      {
         throw new ManifestError($"{path}: schema must be {SCHEMA}");
      }

      if (file.get("stats") is not JsonArray { Count: > 0 } stats || !stats.All(name => name is string))
      {
         throw new ManifestError($"{path}: stats must list the stat names (the per-stat roles' elements)");
      }

      if (stats.Count > MAX_STATS)
      {
         throw new ManifestError($"{path}: {stats.Count} stats, this platform's engine holds at most {MAX_STATS}");
      }

      return new Reader(stats.Count, false).read(file.get("monster_layout"), $"{path}: monster_layout");
   }

   private static uint hash(string text)
   {
      return Encoding.UTF8.GetBytes(text).Aggregate(HASH_BASIS, (hash, b) => unchecked((hash ^ b) * HASH_PRIME));
   }

   private sealed record Role(string name, int width, int count, Count rule, int? widest = null);

   private sealed record CustomRole(string name, int width, int count, bool is_stored);

   private sealed class Reader(int stats, bool for_battle = true)
   {
      private readonly int[] widths = registry.Select(role => role.width).ToArray();
      private readonly OrderedDictionary<string, RecordRole> found = [];
      private readonly List<string> custom = [];
      private readonly List<string> computed = [];
      private int moves = DEFAULT_MOVES;
      private int bits;

      public RecordLayout read(object? given, string where)
      {
         int party = DEFAULT_PARTY;
         object? defaults = new JsonObject();
         string defaults_where = $"{where}.transfer_defaults";

         if (given is JsonObject layout)
         {
            BattleManifest.check_keys(layout, ["party_size", "move_slots", "roles", "transfer_defaults", "status_bits"],
                                      where);
            moves = BattleManifest.integer(layout.get("move_slots", (long)DEFAULT_MOVES), 1, MAX_MOVES,
                                           $"{where}.move_slots");
            party = BattleManifest.integer(layout.get("party_size", (long)DEFAULT_PARTY), 1, MAX_PARTY,
                                           $"{where}.party_size");
            defaults = layout.get("transfer_defaults", defaults);
            given = layout.get("roles");
            where = $"{where}.roles";

            if (layout.get("status_bits", "auto") is not "auto")
            {
               BattleManifest.integer(layout.get("status_bits"), 1, MAX_STATUS_BITS, $"{where}: status_bits");
            }
         }

         if (given is not JsonArray { Count: > 0 } entries)
         {
            throw new ManifestError($"{where}: a list of role entries");
         }

         read_roles(entries, where);

         if (for_battle && required.Except(found.Keys).ToList() is { Count: > 0 } missing)
         {
            throw new ManifestError($"{where}: battles need the role(s) {string.Join(", ", missing)}");
         }

         int bytes = words(bits) * (WORD / BYTE);

         if (bytes > MAX_RECORD_BYTES)
         {
            throw new ManifestError($"{where}: the record needs {bytes} bytes, the engine stores at most " +
                                    $"{MAX_RECORD_BYTES}");
         }

         check_keys_differ(where);
         check_defaults(defaults, defaults_where);
         return new RecordLayout(found, party);
      }

      private static int words(int bits) => (bits + WORD - 1) / WORD;

      private void read_roles(JsonArray entries, string where)
      {
         // The part boxes keep comes first, then the one only a party has.
         List<(object? entry, string where, bool is_party)> all =
            entries.Select((entry, i) => (entry, $"{where}[{i}]", is_party(entry, $"{where}[{i}]"))).ToList();
         bool has_party = false;

         foreach ((object? entry, string at, bool party) in all.OrderBy(role => role.is_party))
         {
            if (party && !has_party)
            {
               has_party = true;
               bits = words(bits) * WORD;
            }

            read_role(entry, at);
         }
      }

      private static bool is_party(object? entry, string where)
      {
         if (entry is not JsonObject role || !role.TryGetValue("party", out object? given))
         {
            return false;
         }

         if (given is not bool party)
         {
            throw new ManifestError($"{where}.party: true (only party members hold it) or false");
         }

         return !party || role.get("stored", true) is not false ? party : throw new ManifestError(
            $"{where}: an unstored role takes no record bits, so it has no part");
      }

      private void read_role(object? entry, string where)
      {
         JsonObject? given = entry as JsonObject;
         CustomRole? own = given?.ContainsKey("custom") == true ? custom_role(given, where) : null;
         object? named = own is not null ? own.name : entry;

         if (given is not null && own is null)
         {
            BattleManifest.check_keys(given, ["role", "width", "count", "party"], where);
            named = given.get("role");

            if (engine_role(named) is { rule: Count.Retired })
            {
               string shown = JsonText.repr(named);
               throw new ManifestError($"{where}: {shown} is a custom role now: {{\"custom\": {shown}, " +
                                       "\"width\": ...}");
            }
         }

         Role? role = own is null ? engine_role(named) : null;

         if (role is { rule: Count.Retired })
         {
            own = new CustomRole(role.name, role.width, role.count, true);
         }

         if (own is null && role is null)
         {
            string roles = string.Join(", ", registry.Where(r => r.rule != Count.Retired).Select(r => r.name));
            throw new ManifestError($"{where}: unknown role {JsonText.repr(named)} (engine roles: {roles}; or " +
                                    "{\"custom\": name, \"width\": bits})");
         }

         string name = (string)named!;

         if (found.ContainsKey(name) || computed.Contains(name))
         {
            throw new ManifestError($"{where}: role {JsonText.repr(name)} listed twice");
         }

         if (own is not null)
         {
            if (custom.Count + computed.Count >= MAX_CUSTOM)
            {
               throw new ManifestError($"{where}: at most {MAX_CUSTOM} custom roles (stored and unstored)");
            }

            if (!own.is_stored)
            {
               computed.Add(name);
               return;
            }

            found[name] = new RecordRole(FIRST_CUSTOM + custom.Count, own.width, own.count);
            custom.Add(name);
         }
         else
         {
            found[name] = shape(given, role!, where);
         }

         int size = found[name].width * found[name].count;
         bits = (size >= BYTE ? (bits + BYTE - 1) / BYTE * BYTE : bits) + size;
      }

      private RecordRole shape(JsonObject? given, Role role, string where)
      {
         int id = Array.IndexOf(registry, role);
         int count = role.rule switch { Count.Stat => stats, Count.Move => moves, _ => role.count };

         if (given?.ContainsKey("width") == true)
         {
            widths[id] = role.widest is int widest
               ? BattleManifest.integer(given.get("width"), 1, widest, $"{where}.width")
               : throw new ManifestError($"{where}: the width of role {JsonText.repr(role.name)} is fixed " +
                                         $"({role.width} bits)");
         }

         if (given?.ContainsKey("count") == true)
         {
            string fixed_by = role.rule switch { Count.Move => "move_slots", Count.Stat => "stats", _ => "1" };
            count = role.rule == Count.Chosen
               ? BattleManifest.integer(given.get("count"), 1, role.count, $"{where}.count")
               : throw new ManifestError($"{where}: the count of role {JsonText.repr(role.name)} is fixed by the " +
                                         $"layout ({fixed_by})");
         }

         return new RecordRole(id, widths[id], count);
      }

      private static CustomRole custom_role(JsonObject entry, string where)
      {
         BattleManifest.check_keys(entry, ["custom", "width", "count", "default", "stored", "party"], where);

         if (entry.text("custom") is not string name || !BattleManifest.is_identifier(name))
         {
            throw new ManifestError($"{where}: custom must be a lower-case identifier, got " +
                                    JsonText.repr(entry.get("custom")));
         }

         if (engine_role(name) is { rule: not Count.Retired })
         {
            throw new ManifestError($"{where}: {JsonText.repr(name)} is an engine role (list it by name)");
         }

         if (!entry.ContainsKey("width"))
         {
            throw new ManifestError($"{where}: a custom role needs a width (1-{MAX_WIDTH} bits)");
         }

         int width = BattleManifest.integer(entry.get("width"), 1, MAX_WIDTH, $"{where}.width");
         int count = BattleManifest.integer(entry.get("count", 1L), 1, byte.MaxValue, $"{where}.count");
         check_number(entry.get("default", 0L), width, $"{where}.default");
         return entry.get("stored", true) is bool stored
            ? new CustomRole(name, width, count, stored)
            : throw new ManifestError($"{where}.stored: true (the record holds it) or false (computed on read)");
      }

      private static void check_number(object? value, int width, string where)
      {
         long highest = (1L << width) - 1;

         if (value is not long number || number < 0 || number > highest)
         {
            throw new ManifestError($"{where}: must be an integer 0-{highest}, got {JsonText.repr(value)}");
         }
      }

      private static Role? engine_role(object? name) => registry.FirstOrDefault(role => role.name == name as string);

      private void check_keys_differ(string where)
      {
         Dictionary<uint, string> seen = [];

         foreach (string name in custom)
         {
            uint key = hash($"role:{name}");

            if (!seen.TryAdd(key, name))
            {
               throw new ManifestError($"{where}: the custom roles {JsonText.repr(seen[key])} and " +
                                       $"{JsonText.repr(name)} have the same transfer key 0x{key:X8}; rename one");
            }
         }
      }

      private void check_defaults(object? given, string where)
      {
         if (given is not JsonObject defaults)
         {
            throw new ManifestError($"{where}: an object {{stat name: value or {{per-stat role: value}}}}");
         }

         List<string> held = registry.Where(role => role.rule == Count.Stat && found.ContainsKey(role.name))
                                     .Select(role => role.name).ToList();

         foreach ((string stat, object? value) in defaults)
         {
            IEnumerable<KeyValuePair<string, object?>> each = value as JsonObject ??
               held.Select(role => KeyValuePair.Create(role, value));
            List<KeyValuePair<string, object?>> by_role = each.ToList();

            foreach ((string role, _) in by_role)
            {
               if (!held.Contains(role))
               {
                  string roles = held.Count > 0 ? string.Join(", ", held) : "none";
                  throw new ManifestError($"{where}.{stat}: {JsonText.repr(role)} is no per-stat role of the layout " +
                                          $"({roles})");
               }
            }

            foreach ((string role, object? number) in by_role)
            {
               check_number(number, found[role].width, $"{where}.{stat}.{role}");
            }
         }
      }
   }
}
