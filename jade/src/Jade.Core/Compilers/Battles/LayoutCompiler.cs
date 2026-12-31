using System.Text;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;
using static Jade.Core.Compilers.Battles.RecordLayout;

namespace Jade.Core.Compilers.Battles;

/// <summary>Checks the layout of a creature's record (structure "monster_layout") and places its roles.</summary>
internal static class LayoutCompiler
{
   /// <summary>Move slots of a layout that doesn't say.</summary>
   public const int DEFAULT_MOVE_SLOTS = 4;

   /// <summary>Most move slots.</summary>
   public const int MAX_MOVE_SLOTS = 8;

   /// <summary>Creatures of a party of a layout that doesn't say.</summary>
   public const int DEFAULT_PARTY_SIZE = 6;

   /// <summary>Most custom roles.</summary>
   public const int MAX_CUSTOM_ROLES = 32;

   /// <summary>Most elements of a custom role.</summary>
   public const int MAX_CUSTOM_COUNT = 255;

   /// <summary>Most bits of an element.</summary>
   public const int MAX_ROLE_BITS = 32;

   /// <summary>Most bits of the status in its role.</summary>
   public const int MAX_STATUS_BITS = 6;

   /// <summary>The roles every battle needs.</summary>
   public static readonly IReadOnlyList<string> REQUIRED_ROLES =
      ["species_key", "level", "experience", "moves", "primary_status"];

   private const int USUAL_STAT_COUNT = 6;
   private const int USUAL_STATUS_BITS = 4;
   private const int AUTO_STATUS_SHARE = 2;
   private const int BITS_PER_BYTE = 8;
   private const int BITS_PER_WORD = 32;
   private const int BYTES_PER_WORD = 4;
   private const string AUTO = "auto";
   private const string STATUS_ROLE = "primary_status";

   private const uint HASH_BASIS = 0x811C9DC5;
   private const uint HASH_PRIME = 0x01000193;
   private const int STAT_COUNT_TAG = 0x100;
   private const int WIDTH_TAG = 0x200;
   private const int COUNT_TAG = 0x300;
   private const int CUSTOM_TAG = 0x400;
   private const int PARTY_SIZE_TAG = 0x500;
   private const int STATUS_BITS_TAG = 0x600;
   private const int PARTY_ROLE_TAG = 0x700;

   private static readonly HashSet<string> layout_keys =
      ["party_size", "move_slots", "roles", "transfer_defaults", "status_bits"];

   private static readonly HashSet<string> role_keys = ["role", "width", "count", "party"];

   private static readonly HashSet<string> custom_keys = ["custom", "width", "count", "default", "stored", "party"];

   /// <summary>A hash of a name.</summary>
   public static uint name_hash(string name)
   {
      return Encoding.UTF8.GetBytes(name).Aggregate(HASH_BASIS, (hash, part) => fold(hash, part));
   }

   /// <summary>The key a custom role has in a transfer between games.</summary>
   public static uint role_key(string name) => name_hash("role:" + name);

   /// <summary>The key a stat has in a transfer between games.</summary>
   public static uint stat_key(string transfer) => name_hash("stat:" + transfer);

   /// <summary>Joins a number to a hash.</summary>
   public static uint fold(uint hash, uint value) => unchecked((hash ^ value) * HASH_PRIME);

   /// <summary>A hash of some numbers.</summary>
   public static uint hash_of(IEnumerable<uint> values) => values.Aggregate(HASH_BASIS, fold);

   /// <summary>Refuses names whose keys are the same.</summary>
   public static void check_key_collisions(IEnumerable<string> names, Func<string, uint> key, string what,
                                           string where)
   {
      Dictionary<uint, string> seen = [];

      foreach (string name in names)
      {
         uint own = key(name);

         if (seen.TryGetValue(own, out string? other))
         {
            throw new ManifestError($"{where}: the {what} {quote(other)} and {quote(name)} have the same transfer " +
                                    $"key 0x{own:X8}; rename one");
         }

         seen[own] = name;
      }
   }

   /// <summary>Refuses a layout that doesn't state its party size and move slots.</summary>
   public static void require_counts(object? layout, string where)
   {
      if (layout is not JsonObject given)
      {
         throw new ManifestError($"{where}: an object {{\"party_size\": n, \"move_slots\": n, \"roles\": [...]}} (a " +
                                 "battle states its party size and move slots)");
      }

      List<string> missing = new[] { "party_size", "move_slots" }.Where(key => !given.ContainsKey(key)).ToList();

      if (missing.Count > 0)
      {
         throw new ManifestError($"{where}: needs {string.Join(", ", missing)} (no default)");
      }
   }

   /// <summary>Checks a layout and places its roles.</summary>
   /// <param name="given">The layout: an object, or a list of roles.</param>
   /// <param name="where">Where it stands.</param>
   /// <param name="limits">What the platform holds.</param>
   /// <param name="stat_count">Stats per creature.</param>
   /// <param name="status_count">Statuses of the battle.</param>
   /// <param name="for_battle">Whether the roles a battle needs must be there.</param>
   public static RecordLayout compile(object? given, string where, PlatformLimits limits, int stat_count,
                                      int status_count = 0, bool for_battle = true)
   {
      int move_slots = DEFAULT_MOVE_SLOTS;
      int party_size = DEFAULT_PARTY_SIZE;
      object? defaults = new JsonObject();
      object? status_choice = AUTO;
      string defaults_where = $"{where}.transfer_defaults";
      object? roles = given;

      if (given is JsonObject layout)
      {
         check_keys(layout, layout_keys, where);
         move_slots = integer(layout.get("move_slots", (long)DEFAULT_MOVE_SLOTS), 1, MAX_MOVE_SLOTS,
                              $"{where}.move_slots");
         party_size = integer(layout.get("party_size", (long)DEFAULT_PARTY_SIZE), 1, limits.max_party_size,
                              $"{where}.party_size");
         defaults = layout.get("transfer_defaults", defaults);
         status_choice = layout.get("status_bits", AUTO);
         roles = layout.get("roles");
         where = $"{where}.roles";
      }

      int status_bits = status_id_bits(status_choice, status_count, $"{where}: status_bits");

      if (roles is not JsonArray { Count: > 0 } entries)
      {
         throw new ManifestError($"{where}: a list of role entries");
      }

      Builder builder = new(where, stat_count, move_slots);
      builder.add_all(entries);
      return builder.finish(party_size, status_bits, limits.max_record_bytes, for_battle, defaults, defaults_where);
   }

   /// <summary>Refuses a layout whose roles are too narrow for the battle's data.</summary>
   public static void check_fits(RecordLayout layout, IEnumerable<(string role, long highest)> needs, string where)
   {
      foreach ((string role, long highest) in needs)
      {
         int id = number_of(role);

         if (layout.offsets[id] != ABSENT && highest > layout.highest_value(role))
         {
            throw new ManifestError($"{where}: role {quote(role)} is {layout.widths[id]} bits wide, the data needs " +
                                    $"values up to {highest}");
         }
      }
   }

   private static int bit_length(int value) => value == 0 ? 0 : (int)Math.Log2(value) + 1;

   /// <summary>The bits of a status in the record.</summary>
   public static int status_id_bits(object? choice, int status_count, string where)
   {
      int width = ROLES[number_of(STATUS_ROLE)].width;
      int need = Math.Max(1, bit_length(status_count));

      if (need > MAX_STATUS_BITS)
      {
         throw new ManifestError($"{where}: {status_count} statuses need {need} status bits; at most " +
                                 $"{MAX_STATUS_BITS}");
      }

      if (choice is AUTO)
      {
         return Math.Max(Math.Min(width / AUTO_STATUS_SHARE, MAX_STATUS_BITS), need);
      }

      int bits = integer(choice, 1, Math.Min(width, MAX_STATUS_BITS), where);
      return bits >= need
         ? bits
         : throw new ManifestError($"{where}: {bits} bits hold ids up to {(1 << bits) - 1}, the data has " +
                                   $"{status_count} statuses");
   }

   /// <summary>Places the roles one after the other.</summary>
   private sealed class Builder(string where, int stat_count, int move_slots)
   {
      private readonly int[] offsets = Enumerable.Repeat(ABSENT, ROLES.Count).ToArray();
      private readonly int[] widths = ROLES.Select(role => role.width).ToArray();

      private readonly int[] counts = ROLES.Select(role => role.rule switch
      {
         CountRule.Stat => stat_count,
         CountRule.Move => move_slots,
         _ => role.count,
      }).ToArray();

      private readonly List<CustomRole> custom = [];
      private readonly List<CustomRole> unstored = [];
      private readonly List<string> seen = [];
      private readonly List<string> party_roles = [];
      private int bit;
      private int? box_bytes;
      private uint hash = HASH_BASIS;

      /// <summary>Places every role: first those a creature keeps in a box, then those of party members.</summary>
      public void add_all(JsonArray entries)
      {
         List<(string place, object? entry, bool in_party)> all =
            entries.Select((entry, i) => ($"{where}[{i}]", entry, is_party_role(entry, $"{where}[{i}]"))).ToList();

         foreach ((string place, object? entry, bool in_party) in all.OrderBy(role => role.in_party))
         {
            if (in_party && box_bytes is null)
            {
               box_bytes = bytes_of(bit);
               bit = box_bytes.Value * BITS_PER_BYTE;
            }

            add(entry, in_party, place);
         }
      }

      /// <summary>The finished layout.</summary>
      public RecordLayout finish(int party_size, int status_bits, int max_bytes, bool for_battle, object? defaults,
                                 string defaults_where)
      {
         uint record_hash = hash;

         if (party_size != DEFAULT_PARTY_SIZE)
         {
            hash = fold(hash, (uint)(PARTY_SIZE_TAG | party_size));
         }

         if (status_bits != USUAL_STATUS_BITS)
         {
            hash = fold(hash, (uint)(STATUS_BITS_TAG | status_bits));
            record_hash = fold(record_hash, (uint)(STATUS_BITS_TAG | status_bits));
         }

         List<string> missing = for_battle ? REQUIRED_ROLES.Where(role => !seen.Contains(role)).ToList() : [];

         if (missing.Count > 0)
         {
            throw new ManifestError($"{where}: battles need the role(s) {string.Join(", ", missing)}");
         }

         int bytes = bytes_of(bit);

         if (bytes > max_bytes)
         {
            throw new ManifestError($"{where}: the record needs {bytes} bytes, the engine stores at most {max_bytes}");
         }

         check_key_collisions(custom.Select(role => role.name), role_key, "custom roles", where);
         List<CustomRole> computed = unstored.Select(
            (role, i) => role with { id = FIRST_CUSTOM + custom.Count + i }).ToList();
         OrderedDictionary<string, int> ids = [];

         foreach (string name in seen)
         {
            ids[name] = custom.FirstOrDefault(role => role.name == name)?.id ?? number_of(name);
         }

         foreach (CustomRole role in computed)
         {
            ids[role.name] = role.id;
         }

         return new RecordLayout
         {
            offsets = offsets, widths = widths, counts = counts, custom = custom, unstored = computed, ids = ids,
            roles = seen, bytes = bytes, bits = bit, hash = hash, record_hash = record_hash, stat_count = stat_count,
            move_slots = move_slots, party_size = party_size, status_bits = status_bits,
            transfer_defaults = transfer_defaults(defaults, defaults_where), box_bytes = box_bytes ?? bytes,
            party_roles = party_roles,
         };
      }

      private static int bytes_of(int bits) => (bits + BITS_PER_WORD - 1) / BITS_PER_WORD * BYTES_PER_WORD;

      private static bool is_party_role(object? entry, string place)
      {
         if (entry is not JsonObject role || !role.TryGetValue("party", out object? given))
         {
            return false;
         }

         if (given is not bool in_party)
         {
            throw new ManifestError($"{place}.party: true (only party members hold it) or false");
         }

         return in_party && role.get("stored", true) is false
            ? throw new ManifestError($"{place}: an unstored role takes no record bits, so it has no part")
            : in_party;
      }

      private void add(object? given, bool in_party, string place)
      {
         JsonObject? entry = given as JsonObject;
         CustomRole? own = null;
         bool is_stored = true;
         object? named = given;

         if (entry?.ContainsKey("custom") == true)
         {
            (own, is_stored) = custom_role(entry, place);
            named = own.name;
         }
         else if (entry is not null)
         {
            check_keys(entry, role_keys, place);
            named = entry.get("role");

            if (position(RETIRED_ROLES, named) >= 0)
            {
               throw new ManifestError($"{place}: {quote(named)} is a custom role now: {{\"custom\": {quote(named)}, " +
                                       "\"width\": ...}");
            }
         }

         if (own is null && named is string retired && RETIRED_ROLES.Contains(retired))
         {
            // The bare name of a retired role: the custom role with its old shape.
            EngineRole shape = ROLES[number_of(retired)];
            own = new CustomRole { name = retired, width = shape.width, count = shape.count, default_value = 0 };
         }

         if (named is not string name || (own is null && number_of(name) < 0))
         {
            throw new ManifestError($"{place}: unknown role {quote(named)} (engine roles: " +
                                    $"{string.Join(", ", ROLE_NAMES.Except(RETIRED_ROLES))}; or {{\"custom\": name, " +
                                    "\"width\": bits})");
         }

         if (seen.Contains(name) || unstored.Any(role => role.name == name))
         {
            throw new ManifestError($"{place}: role {quote(name)} listed twice");
         }

         if (own is not null && custom.Count + unstored.Count >= MAX_CUSTOM_ROLES)
         {
            throw new ManifestError($"{place}: at most {MAX_CUSTOM_ROLES} custom roles (stored and unstored)");
         }

         if (!is_stored)
         {
            unstored.Add(own!);
            return;
         }

         seen.Add(name);

         if (in_party)
         {
            party_roles.Add(name);
            hash = fold(hash, PARTY_ROLE_TAG);
         }

         if (own is null)
         {
            place_engine_role(number_of(name), entry, place);
         }
         else
         {
            place_custom_role(own);
         }
      }

      private static (CustomRole role, bool is_stored) custom_role(JsonObject entry, string place)
      {
         check_keys(entry, custom_keys, place);
         object? name = entry["custom"];

         if (!is_identifier(name))
         {
            throw new ManifestError($"{place}: custom must be a lower-case identifier, got {quote(name)}");
         }

         if (number_of((string)name!) >= 0 && !RETIRED_ROLES.Contains((string)name!))
         {
            throw new ManifestError($"{place}: {quote(name)} is an engine role (list it by name)");
         }

         if (!entry.ContainsKey("width"))
         {
            throw new ManifestError($"{place}: a custom role needs a width (1-{MAX_ROLE_BITS} bits)");
         }

         int width = integer(entry["width"], 1, MAX_ROLE_BITS, $"{place}.width");
         CustomRole role = new()
         {
            name = (string)name!, width = width,
            count = integer(entry.get("count", 1L), 1, MAX_CUSTOM_COUNT, $"{place}.count"),
            default_value = whole(entry.get("default", 0L), 0, (1L << width) - 1, $"{place}.default"),
         };
         return entry.get("stored", true) is bool is_stored
            ? (role, is_stored)
            : throw new ManifestError($"{place}.stored: true (the record holds it) or false (computed on read)");
      }

      private void place_custom_role(CustomRole role)
      {
         align(role.width * role.count);
         bool is_old_shape = RETIRED_ROLES.Contains(role.name) &&
                             ROLES[number_of(role.name)] is EngineRole old && role.width == old.width &&
                             role.count == old.count;

         // The old shape keeps the hash its records always had.
         uint[] parts = is_old_shape
            ? [(uint)number_of(role.name)]
            : [CUSTOM_TAG, role.name_hash, (uint)role.width, (uint)role.count];
         hash = parts.Aggregate(hash, fold);
         custom.Add(role with { id = FIRST_CUSTOM + custom.Count, offset = bit });
         bit += role.width * role.count;
      }

      private void place_engine_role(int id, JsonObject? entry, string place)
      {
         EngineRole role = ROLES[id];

         if (entry?.ContainsKey("width") == true)
         {
            widths[id] = role.max_width is int widest
               ? integer(entry["width"], 1, widest, $"{place}.width")
               : throw new ManifestError($"{place}: the width of role {quote(role.name)} is fixed ({role.width} bits)");
         }

         if (entry?.ContainsKey("count") == true)
         {
            string fixed_by = role.rule switch
            {
               CountRule.Move => "move_slots",
               CountRule.Stat => "stats",
               _ => "1",
            };
            counts[id] = role.max_count is int most
               ? integer(entry["count"], 1, most, $"{place}.count")
               : throw new ManifestError($"{place}: the count of role {quote(role.name)} is fixed by the layout " +
                                         $"({fixed_by})");
         }

         int size = widths[id] * counts[id];
         align(size);
         offsets[id] = bit;
         hash = fold(hash, (uint)id);

         if (role.rule == CountRule.Stat && stat_count != USUAL_STAT_COUNT)
         {
            hash = fold(hash, (uint)(STAT_COUNT_TAG | stat_count));
         }

         if (widths[id] != role.width)
         {
            hash = fold(hash, (uint)(WIDTH_TAG | widths[id]));
         }

         if (role.rule is CountRule.Move or CountRule.Chosen && counts[id] != role.count)
         {
            hash = fold(hash, (uint)(COUNT_TAG | counts[id]));
         }

         bit += size;
      }

      /// <summary>Roles of a byte or more start at a byte, which is cheaper to read.</summary>
      private void align(int size)
      {
         if (size >= BITS_PER_BYTE)
         {
            bit = (bit + BITS_PER_BYTE - 1) / BITS_PER_BYTE * BITS_PER_BYTE;
         }
      }

      private OrderedDictionary<string, OrderedDictionary<string, int>> transfer_defaults(object? given, string place)
      {
         if (given is not JsonObject defaults)
         {
            throw new ManifestError($"{place}: an object {{stat name: value or {{per-stat role: value}}}}");
         }

         List<string> held = PER_STAT_ROLES.Where(role => offsets[number_of(role)] != ABSENT).ToList();
         OrderedDictionary<string, OrderedDictionary<string, int>> found = [];

         foreach ((string stat, object? value) in defaults)
         {
            OrderedDictionary<string, object?> per_role =
               value as JsonObject ?? new OrderedDictionary<string, object?>(
                  held.Select(role => KeyValuePair.Create(role, value)));

            if (per_role.Keys.FirstOrDefault(role => !held.Contains(role)) is string wrong)
            {
               throw new ManifestError($"{place}.{stat}: {quote(wrong)} is no per-stat role of the layout " +
                                       $"({listed(held)})");
            }

            found[stat] = new OrderedDictionary<string, int>(per_role.Select(entry => KeyValuePair.Create(
               entry.Key, integer(entry.Value, 0, (1 << widths[number_of(entry.Key)]) - 1,
                                  $"{place}.{stat}.{entry.Key}"))));
         }

         return found;
      }
   }
}
