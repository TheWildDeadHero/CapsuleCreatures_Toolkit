using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>The names a species' references are looked up in.</summary>
/// <param name="types">The types.</param>
/// <param name="passives">The passives.</param>
/// <param name="moves">The moves.</param>
/// <param name="growth">The growth curves.</param>
/// <param name="stats">The stats.</param>
/// <param name="slots">The passive slots.</param>
/// <param name="fields">The species fields.</param>
internal sealed record SpeciesScope(NameIndex types, NameIndex passives, NameIndex moves, IReadOnlyList<string> growth,
                                    IReadOnlyList<string> stats, IReadOnlyList<PassiveSlot> slots,
                                    IReadOnlyList<SpeciesField> fields);

/// <summary>Checks species with their passive slots and fields.</summary>
internal static class SpeciesCompiler
{
   /// <summary>Most entries of a learnset.</summary>
   public const int MAX_LEARNSET = 255;

   /// <summary>Most moves learned at one level.</summary>
   public const int MAX_LEARN_PER_LEVEL = 4;

   /// <summary>Most species fields.</summary>
   public const int MAX_FIELDS = 16;

   /// <summary>Most bits of a species field.</summary>
   public const int MAX_FIELD_BITS = 31;

   /// <summary>What a species' key is made of.</summary>
   public const string KEY_SPACE = "species";

   private const string SLOT_NAME = "passive";
   private static readonly HashSet<string> slot_keys = ["name", "rolled"];
   private static readonly HashSet<string> field_keys = ["name", "width", "default", "values"];

   private static readonly HashSet<string> species_keys =
   [
      "name", "types", "base", "passives", "growth", "exp_yield", "front", "back", "learnset", "fields", "transforms",
      "forms", "teachable", "combine_moves", "unowned_items",
   ];

   /// <summary>Checks the passive slots.</summary>
   public static List<PassiveSlot> compile_slots(object? value, int most, string where)
   {
      if (value is null)
      {
         return [new PassiveSlot(SLOT_NAME, true)];
      }

      if (value is not JsonArray entries || entries.Count < 1 || entries.Count > most)
      {
         throw new ManifestError($"{where}: passive_slots: a list of 1 to {most} passive slots (this platform's " +
                                 $"engine holds {most})");
      }

      List<PassiveSlot> slots = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: passive_slots[{i}]";
         JsonObject entry = check_keys(entries[i], slot_keys, place);
         object? name = entry.get("name");

         if (!is_identifier(name))
         {
            throw new ManifestError($"{place}.name: a lower-case identifier, got {quote(name)}");
         }

         if (slots.Any(other => other.name == (string)name!))
         {
            throw new ManifestError($"{place}: passive slot {quote(name)} is declared twice");
         }

         slots.Add(new PassiveSlot((string)name!, flag(entry, "rolled", true, place)));
      }

      return slots;
   }

   /// <summary>Checks the species fields.</summary>
   public static List<SpeciesField> compile_fields(object? value, string where)
   {
      if ((value ?? new JsonArray()) is not JsonArray { Count: <= MAX_FIELDS } entries)
      {
         throw new ManifestError($"{where}: species_fields: a list of at most {MAX_FIELDS} fields");
      }

      List<SpeciesField> fields = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: species_fields[{i}]";
         SpeciesField field = one_field(check_keys(entries[i], field_keys, place), place);

         fields.Add(field);
      }

      return fields;

      SpeciesField one_field(JsonObject entry, string place)
      {
         object? name = entry.get("name");

         if (!is_identifier(name))
         {
            throw new ManifestError($"{place}.name: a lower-case identifier, got {quote(name)}");
         }

         if (fields.Any(other => other.name == (string)name!))
         {
            throw new ManifestError($"{place}.name: {quote(name)} declared twice");
         }

         int width = integer(entry.get("width"), 1, MAX_FIELD_BITS, $"{place}.width");
         SpeciesField field = new((string)name!, width, names_of_values(entry, width, place), 0);
         return field with { usual = field_value(entry.get("default", 0L), field, $"{place}.default") };
      }
   }

   /// <summary>The value of a species field, given as a number or by name.</summary>
   public static int field_value(object? value, SpeciesField field, string where)
   {
      if (value is not string name)
      {
         return integer(value, 0, field.max, where);
      }

      int index = position(field.values, name);
      return index >= 0
         ? index
         : throw new ManifestError($"{where}: {quote(name)} is not a value of {quote(field.name)} " +
                                   $"({listed(field.values, "it names no values")})");
   }

   /// <summary>Checks the species; the result is in the order of their keys.</summary>
   public static List<SpeciesInfo> compile(JsonArray entries, SpeciesScope scope, int level_max, int types_per_species,
                                           string where, BattleTexts texts)
   {
      List<SpeciesInfo> species = entries.Select((value, i) =>
      {
         string place = $"{where}: species[{i}] ({shown((value as JsonObject)?.get("name"))})";
         return one(check_keys(value, species_keys, place), scope, level_max, types_per_species, place, texts);
      }).OrderBy(found => found.key).ToList();

      for (int i = 1; i < species.Count; i++)
      {
         if (species[i - 1].key == species[i].key)
         {
            throw new ManifestError($"{where}: species {quote(species[i - 1].name)} and {quote(species[i].name)} " +
                                    "have the same key");
         }
      }

      return species;
   }

   /// <summary>The number of a passive slot, given by name or number.</summary>
   public static int slot_of(object? value, IReadOnlyList<PassiveSlot> slots, string where)
   {
      if (value is not string name)
      {
         return integer(value, 0, slots.Count - 1, where);
      }

      return choice(name, slots.Select(slot => slot.name).ToList(), where, "one of the passive slots");
   }

   private static List<string> names_of_values(JsonObject entry, int width, string place)
   {
      if (entry.get("values", new JsonArray()) is not JsonArray values || !values.All(is_identifier))
      {
         throw new ManifestError($"{place}.values: a list of lower-case identifiers (value 0 first)");
      }

      if (values.Distinct().Count() != values.Count)
      {
         throw new ManifestError($"{place}.values: a name is given twice");
      }

      return values.Count <= 1L << width
         ? values.Cast<string>().ToList()
         : throw new ManifestError($"{place}.values: {values.Count} names do not fit {width} bits");
   }

   private static SpeciesInfo one(JsonObject entry, SpeciesScope scope, int level_max, int types_per_species,
                                  string place, BattleTexts texts)
   {
      if (entry.get("types", new JsonArray()) is not JsonArray given_types || given_types.Count < 1 ||
          given_types.Count > types_per_species)
      {
         throw new ManifestError($"{place}.types: 1 to {types_per_species} types (chart.types_per_species)");
      }

      List<int> types = given_types.Select(type => scope.types.of(type, $"{place}.types")).ToList();

      if (entry.get("base") is not JsonArray given_base || given_base.Count != scope.stats.Count)
      {
         throw new ManifestError($"{place}.base: {scope.stats.Count} base stats ({string.Join(" ", scope.stats)})");
      }

      List<int> base_stats = given_base.Select(value => integer(value, 1, U16_MAX, $"{place}.base")).ToList();
      List<int> passives = passives_of(entry, scope, place);
      int growth = position(scope.growth, entry.get("growth"));

      if (growth < 0)
      {
         throw new ManifestError($"{place}.growth: one of {string.Join(", ", scope.growth)}");
      }

      List<(int, int)> learnset = learnset_of(entry, scope, level_max, place);
      OrderedDictionary<string, int> fields = fields_of(entry, scope, place);
      List<int>? teachable = teachable_of(entry.get("teachable"), scope, place);
      string name = entry.text("name") ?? throw new ManifestError($"{place}: needs a name");
      return new SpeciesInfo
      {
         name = name, key = asset_key($"{KEY_SPACE}:{name}", place),
         text = texts.text(name, $"{place}.name"), teachable = teachable, front = picture("front"),
         back = picture("back"), base_stats = base_stats, passives = passives, growth = growth, learnset = learnset,
         types = [.. types, .. Enumerable.Repeat(NONE8, Rulesets.RulesetLimits.MAX_TYPES_PER - types.Count)],
         exp_yield = integer(entry.get("exp_yield", 0L), 0, U16_MAX, $"{place}.exp_yield"), fields = fields,
      };

      uint picture(string side)
      {
         return is_true(entry.get(side)) ? asset_key(entry[side], $"{place}.{side}") : 0;
      }
   }

   private static List<int> passives_of(JsonObject entry, SpeciesScope scope, string place)
   {
      if (entry.get("passives", new JsonArray()) is not JsonArray given || given.Count > scope.slots.Count)
      {
         throw new ManifestError($"{place}.passives: up to {scope.slots.Count}, one per passive slot " +
                                 $"({string.Join(", ", scope.slots.Select(slot => slot.name))}; structure " +
                                 "passive_slots)");
      }

      return
      [
         .. given.Select(name => name is null ? NONE8 : scope.passives.of(name, $"{place}.passives")),
         .. Enumerable.Repeat(NONE8, scope.slots.Count - given.Count),
      ];
   }

   private static List<(int level, int move)> learnset_of(JsonObject entry, SpeciesScope scope, int level_max,
                                                          string place)
   {
      List<(int level, int move)> learnset = list_of(entry, "learnset").Select((value, i) =>
      {
         string at = $"{place}.learnset[{i}]";
         return value is JsonArray { Count: PAIR } pair
            ? (integer(pair[0], 1, level_max, at), scope.moves.of(pair[1], at))
            : throw new ManifestError($"{at}: [level, move]");
      }).OrderBy(learned => learned.Item1).ToList();
      IGrouping<int, (int, int)>? crowded = learnset.Where(learned => learned.level > 1)
         .GroupBy(learned => learned.level).FirstOrDefault(level => level.Count() > MAX_LEARN_PER_LEVEL);

      if (crowded is not null)
      {
         throw new ManifestError($"{place}.learnset: at most {MAX_LEARN_PER_LEVEL} moves at one level " +
                                 $"({crowded.Key})");
      }

      if (learnset.Count == 0)
      {
         throw new ManifestError($"{place}: needs at least one learnset move");
      }

      return learnset.Count <= MAX_LEARNSET
         ? learnset
         : throw new ManifestError($"{place}: at most {MAX_LEARNSET} learnset entries");
   }

   private static OrderedDictionary<string, int> fields_of(JsonObject entry, SpeciesScope scope, string place)
   {
      if (entry.get("fields", new JsonObject()) is not JsonObject given)
      {
         throw new ManifestError($"{place}.fields: an object {{species field: value}}");
      }

      if (given.Keys.FirstOrDefault(name => scope.fields.All(field => field.name != name)) is string unknown)
      {
         throw new ManifestError($"{place}.fields.{unknown}: not a species field of the structure " +
                                 $"({listed(scope.fields.Select(field => field.name), "none declared")}; " +
                                 "species_fields)");
      }

      OrderedDictionary<string, int> values = [];

      foreach (SpeciesField field in scope.fields)
      {
         values[field.name] = field_value(given.get(field.name, (long)field.usual), field,
                                          $"{place}.fields.{field.name}");
      }

      return values;
   }

   private static List<int>? teachable_of(object? value, SpeciesScope scope, string place)
   {
      if (value is null)
      {
         return null;
      }

      return value is JsonArray names && names.Distinct().Count() == names.Count
         ? names.Select(name => scope.moves.of(name, $"{place}.teachable")).Order().ToList()
         : throw new ManifestError($"{place}.teachable: a list of move names (each once)");
   }
}
