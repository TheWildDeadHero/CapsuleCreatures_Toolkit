using System.Text;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>A value every entry of a bestiary has.</summary>
public sealed record BestiaryParameter
{
   private const int MAX_PARAMETERS = 64;
   private const int MAX_CHOICES = 0xFFFE;
   private const int MAX_FLAGS = 32;
   private const int MAX_SAVE_FLAGS = 31;
   private const int MAX_BITS = 32;
   private const int DEFAULT_BITS = 16;
   private const int MAX_LENGTH = 255;
   private const int BYTE_BITS = 8;
   private const int BYTE_VALUES = 256;
   private const int INDEX_BYTES = 2;
   private const uint HASH_BASIS = 0x811C9DC5;
   private const uint HASH_PRIME = 0x01000193;
   private const string KEY_PREFIX = "bestiary:";
   private static readonly int[] widths = [1, 2, 4];

   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>The kind of its value, or of a list's items.</summary>
   public required string kind { get; init; }

   /// <summary>Whether it is a list.</summary>
   public bool is_list { get; init; }

   /// <summary>Whether its values come from play.</summary>
   public bool is_saved { get; init; }

   /// <summary>The bytes of a value.</summary>
   public int bytes { get; init; } = INDEX_BYTES;

   /// <summary>Whether a value can be negative.</summary>
   public bool is_signed { get; init; }

   /// <summary>The lowest value.</summary>
   public long lowest { get; init; }

   /// <summary>The highest value.</summary>
   public long highest { get; init; }

   /// <summary>The names of a choice.</summary>
   public IReadOnlyList<string> choices { get; init; } = [];

   /// <summary>The names of flags.</summary>
   public IReadOnlyList<string> flags { get; init; } = [];

   /// <summary>Most items of a list.</summary>
   public int most_items { get; init; }

   /// <summary>Most characters of a text.</summary>
   public int most_characters { get; init; }

   /// <summary>The default the file gives, or null.</summary>
   public object? given_default { get; init; }

   /// <summary>The key of its values in a save.</summary>
   public uint save_key { get; init; }

   /// <summary>Whether it counts something in play.</summary>
   public bool is_counter => is_saved && kind == NUMBER && !is_list;

   /// <summary>Reads the parameters of a bestiary.</summary>
   internal static List<BestiaryParameter> read(object? raw, string where)
   {
      if ((raw ?? new JsonArray()) is not JsonArray { Count: <= MAX_PARAMETERS } listed)
      {
         throw new ManifestError($"{where}: parameters lists up to {MAX_PARAMETERS} parameters");
      }

      HashSet<string> taken = [];
      Dictionary<uint, string> saved = [];
      List<BestiaryParameter> found = [];

      foreach ((int i, object? value) in listed.Index())
      {
         BestiaryParameter made = one(value, $"{where}: parameters[{i}]", where, taken);

         if (made.is_saved && !saved.TryAdd(made.save_key, made.name))
         {
            throw new ManifestError($"{where}: parameter {JsonText.repr(made.name)}: its save key equals parameter " +
                                    $"{JsonText.repr(saved[made.save_key])}'s; rename one");
         }

         found.Add(made);
      }

      return found;
   }

   private static BestiaryParameter one(object? value, string at, string where, HashSet<string> taken)
   {
      JsonObject from = value as JsonObject ?? throw new ManifestError($"{at}: expected an object");

      if (from.get("kind") is not string kind || (kind != LIST && !kinds.Contains(kind)))
      {
         throw new ManifestError($"{at}: kind must be one of {string.Join(", ", kinds.Append(LIST))}");
      }

      check_keys(from, kind == AREA ? AREA_PARAMETER : kind, at);
      string name = name_of(from, "name", at, taken);
      string named = $"{where}: parameter {JsonText.repr(name)}";

      if (from.get("storage", ROM) is not string storage || !storages.Contains(storage))
      {
         throw new ManifestError($"{named}: storage must be one of {string.Join(", ", storages)}");
      }

      bool is_saved = storage == SAVE;
      BestiaryParameter made = kind switch
      {
         LIST => list_of(from, is_saved, named),
         TEXT => is_saved
            ? throw new ManifestError($"{named}: a text is ROM data (storage \"rom\")")
            : new BestiaryParameter
            {
               name = name, kind = TEXT,
               most_characters = (int)integer(from.get("max", (long)MAX_LENGTH), 1, MAX_LENGTH, $"{named} max"),
            },
         _ => item(from, kind, named),
      };

      return is_saved && made.flags.Count > MAX_SAVE_FLAGS
         ? throw new ManifestError($"{named}: a save parameter holds up to {MAX_SAVE_FLAGS} flags (a write keeps the " +
                                   "value within the int32 range)")
         : made with
         {
            name = name, is_saved = is_saved, given_default = from.get("default"), save_key = key_of(name),
         };
   }

   private static BestiaryParameter list_of(JsonObject from, bool is_saved, string where)
   {
      if (from.get("of") is not string of || of == TEXT || !kinds.Contains(of))
      {
         throw new ManifestError(
            $"{where}: of names the items' kind: one of {string.Join(", ", kinds.Where(kind => kind != TEXT))}");
      }

      return is_saved
         ? throw new ManifestError($"{where}: a list is ROM data (storage \"rom\")")
         : item(from, of, where) with
         {
            is_list = true,
            most_items = (int)integer(from.get("length", (long)MAX_LENGTH), 1, MAX_LENGTH, $"{where} length"),
         };
   }

   private static BestiaryParameter item(JsonObject from, string kind, string where)
   {
      switch (kind)
      {
         case NUMBER:
            return number(from, where);

         case CHOICE:
            List<string> choices = names(from.get("choices"), "choices", MAX_CHOICES, where);
            return new BestiaryParameter
            {
               name = "", kind = kind, bytes = choices.Count <= BYTE_VALUES ? 1 : INDEX_BYTES,
               highest = choices.Count - 1, choices = choices,
            };

         case FLAGS:
            List<string> flags = names(from.get("flags"), "flags", MAX_FLAGS, where);
            long all = (1L << flags.Count) - 1;
            return new BestiaryParameter
            {
               name = "", kind = kind, bytes = width(0, all), highest = Math.Min(all, int.MaxValue), flags = flags,
            };

         default:
            return new BestiaryParameter { name = "", kind = kind, highest = NO_VALUE };
      }
   }

   private static BestiaryParameter number(JsonObject from, string where)
   {
      long? stated = from.get("bits") is object given ? integer(given, 1, MAX_BITS, $"{where} bits") : null;
      long lowest = integer(from.get("min", 0L), int.MinValue, int.MaxValue, $"{where} min");
      int bits = (int)(stated ?? (from.ContainsKey("max") ? MAX_BITS : DEFAULT_BITS));
      bool is_signed = lowest < 0;
      long top = (1L << (is_signed ? bits - 1 : bits)) - 1;
      long bottom = is_signed ? -(1L << (bits - 1)) : 0;
      long highest = integer(from.get("max", Math.Min(top, int.MaxValue)), lowest, int.MaxValue, $"{where} max");
      return lowest >= bottom && highest <= top
         ? new BestiaryParameter
         {
            name = "", kind = NUMBER, bytes = width(lowest, highest), is_signed = is_signed, lowest = lowest,
            highest = highest,
         }
         : throw new ManifestError(
            $"{where}: [{lowest}, {highest}] does not fit {bits} {(is_signed ? "signed " : "")}bits");
   }

   private static List<string> names(object? raw, string key, int most, string where)
   {
      return raw is JsonArray listed && listed.Count >= 1 && listed.Count <= most &&
             listed.All(name => name is string text && text.Trim().Length > 0) &&
             listed.Distinct().Count() == listed.Count
         ? listed.OfType<string>().ToList()
         : throw new ManifestError($"{where}: {key} lists 1 to {most} unique names");
   }

   private static int width(long lowest, long highest)
   {
      return widths.FirstOrDefault(bytes =>
      {
         long half = 1L << (bytes * BYTE_BITS - 1);
         return (lowest >= 0 && highest < half * 2) || (lowest >= -half && highest < half);
      }, widths[^1]);
   }

   private static uint key_of(string name)
   {
      return Encoding.UTF8.GetBytes(KEY_PREFIX + name)
                     .Aggregate(HASH_BASIS, (hash, b) => unchecked((hash ^ b) * HASH_PRIME));
   }
}
