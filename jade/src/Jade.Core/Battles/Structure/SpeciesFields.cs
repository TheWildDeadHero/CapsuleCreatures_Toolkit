using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A field every species has.</summary>
/// <param name="name">Its name.</param>
/// <param name="width">Its bits.</param>
/// <param name="usual">The value of a species that states none.</param>
/// <param name="is_usual_stated">Whether that value is written.</param>
/// <param name="values">The names of its values.</param>
internal sealed record FieldInfo(string name, object? width, object? usual, bool is_usual_stated, List<string> values)
{
   /// <summary>Its highest value.</summary>
   public long max => SpeciesFields.top_of(width);
}

/// <summary>A field's value in a species.</summary>
internal sealed record FieldValue(FieldInfo field, object? value, bool is_own);

/// <summary>The fields the structure gives every species.</summary>
internal static class SpeciesFields
{
   public const string KEY = "species_fields";
   public const string WIDTH = "width";
   public const string DEFAULT = "default";
   public const string VALUES = "values";
   private const string OWN = "fields";
   private const string SPECIES = BattleKinds.SPECIES;
   private const string RENAME = "Rename species field";

   private static readonly string[] logic_lists = [KEY];

   private static readonly NamedList list = new(
      KEY, "species field", SpeciesCompiler.MAX_FIELDS,
      project => SpeciesCompiler.compile_fields(project.data_of(KEY).get(KEY), "structure"));

   /// <summary>The highest value of a number of bits.</summary>
   public static long top_of(object? width)
   {
      return (1L << (int)(width is long and > 0 and <= SpeciesCompiler.MAX_FIELD_BITS ? (long)width
                             : SpeciesCompiler.MAX_FIELD_BITS)) - 1;
   }

   /// <summary>The fields.</summary>
   public static List<FieldInfo> all(BattleProject project)
   {
      return list.all(project).Select(one => new FieldInfo(one.text(Given.NAME)!, one.get(WIDTH),
                                                           one.get(DEFAULT, 0L), one.ContainsKey(DEFAULT),
                                                           one.texts(VALUES))).ToList();
   }

   /// <summary>The names of the fields.</summary>
   public static List<string> names(BattleProject project) => list.names(project);

   /// <summary>The species that state a field's value.</summary>
   public static List<string> users(BattleProject project, string name)
   {
      return project.battle.data.objects(SPECIES).Where(one => one.child(OWN)?.ContainsKey(name) == true)
                    .Select(one => $"species {StructureWords.shown(one.get(Given.NAME))}").ToList();
   }

   /// <summary>The rules and logic that read a field.</summary>
   public static List<string> readers(BattleProject project, string name)
   {
      return [.. Generation.field_readers(project, name), .. in_logic(project, name),
              .. CombineWords.follow_species_field(project.merged(), name, null)];
   }

   /// <summary>The fields' values in a species.</summary>
   public static List<FieldValue> values_of(BattleProject project, string species)
   {
      JsonObject given = species_entry(project, species).child(OWN) ?? [];
      return all(project).Select(field => new FieldValue(field, given.get(field.name, field.usual),
                                                         given.ContainsKey(field.name))).ToList();
   }

   /// <summary>Adds a field.</summary>
   public static void add(BattleProject project, string name, long width, long? usual = null, int? at = null)
   {
      name = check_name(project, name, null);
      check_width(width);

      if (names(project).Count >= SpeciesCompiler.MAX_FIELDS)
      {
         throw new DocumentError($"at most {SpeciesCompiler.MAX_FIELDS} species fields (the engine's limit)");
      }

      JsonObject one = new() { [Given.NAME] = name, [WIDTH] = width };
      one.put(DEFAULT, usual is long value ? check_value(value, width, $"{name} default") : null);
      list.insert(project, one, at);
   }

   /// <summary>Takes a field away, with the species' values of it.</summary>
   /// <returns>The species that had one.</returns>
   public static List<string> remove(BattleProject project, string name)
   {
      int at = index_of(project, name);
      JsonObject data = project.merged();
      refuse(Generation.field_readers(project, name), "is read by the derived expression of ");
      refuse(in_logic(project, name), "is read by effect logic: ");
      refuse(StructureWords.follow_species_field(data, name, null), "is read by the field rules: ");
      refuse(CombineWords.follow_species_field(data, name, null), "is read by the combination methods: ");
      refuse(Nurseries.follow_species_field(data, name, null), "is named by ");
      List<string> lost = users(project, name);
      list.change(project, () =>
      {
         foreach (JsonObject one in project.battle.data.objects(SPECIES))
         {
            if (one.child(OWN)?.Remove(name) == true && one.child(OWN)!.Count == 0)
            {
               one.Remove(OWN);
            }
         }

         live(project).RemoveAt(at);
      });
      return lost;

      void refuse(List<string> found, string why)
      {
         if (found.Count > 0)
         {
            throw new DocumentError($"species field {JsonText.repr(name)} {why}{string.Join(", ", found)}");
         }
      }
   }

   /// <summary>Renames a field; what names it follows.</summary>
   /// <returns>How many places did.</returns>
   public static int rename(BattleProject project, string old, string name)
   {
      int at = index_of(project, old);
      name = check_name(project, name, old);
      int count = 0;

      if (name == old)
      {
         return 0;
      }

      list.change(project, () =>
      {
         foreach (JsonObject own in project.battle.data.objects(SPECIES).Select(one => one.child(OWN))
                     .OfType<JsonObject>().Where(one => one.ContainsKey(old)))
         {
            own.rename_key(old, name);
            count++;
         }

         ((JsonObject)live(project)[at]!)[Given.NAME] = name;
         JsonObject data = project.merged();
         count += LogicReferences.follow(project, logic_lists, old, name, RENAME).Count;
         count += StructureWords.follow_species_field(data, old, name).Count;
         count += CombineWords.follow_species_field(data, old, name).Count;
         count += Nurseries.follow_species_field(data, old, name).Count;
         count += Generation.rename_field(project, old, name);
         count += Recruit.follow_field(project, old, name) ? 1 : 0;
         count += Transformation.follow_field(project, old, name);
      });
      return count;
   }

   /// <summary>Exchanges a field with a neighbour.</summary>
   public static void move(BattleProject project, string name, int by)
   {
      index_of(project, name);
      list.move(project, name, by);
   }

   /// <summary>Changes a field's number of bits.</summary>
   public static void set_width(BattleProject project, string name, long width)
   {
      JsonObject one = (JsonObject)live(project)[index_of(project, name)]!;
      check_width(width);
      check_value(one.get(DEFAULT, 0L), width, $"{name} default");

      foreach (JsonObject species in project.battle.data.objects(SPECIES))
      {
         if (species.child(OWN)?.TryGetValue(name, out object? value) == true)
         {
            check_value(value, width, $"species {StructureWords.shown(species.get(Given.NAME))} {name}");
         }
      }

      list.change(project, () => one[WIDTH] = width);
   }

   /// <summary>Changes the value of the species that state none.</summary>
   public static void set_default(BattleProject project, string name, object? value)
   {
      JsonObject one = (JsonObject)live(project)[index_of(project, name)]!;

      if (value is string text)
      {
         check_named(text, name, one.texts(VALUES));
      }
      else if (value is not null)
      {
         check_value(value, one.get(WIDTH), $"{name} default");
      }

      list.change(project, () => one.put(DEFAULT, value is 0L ? null : value));
   }

   /// <summary>Changes a species' value of a field; null and the usual value take its own away.</summary>
   public static void set_value(BattleProject project, string species, string name, object? value)
   {
      FieldInfo field = all(project)[index_of(project, name)];

      if (value is string text)
      {
         check_named(text, name, field.values);
      }
      else if (value is not null)
      {
         check_value(value, field.width, $"species {species} {name}");
      }

      JsonObject one = species_entry(project, species);
      list.change(project, () =>
      {
         JsonObject own = one.child(OWN) ?? [];
         own.put(name, Equals(value, field.usual) ? null : value);
         one.put(OWN, own.Count > 0 ? own : null);
      });
   }

   /// <summary>Changes the names of a field's values.</summary>
   public static void set_values(BattleProject project, string name, List<string> values)
   {
      JsonObject one = (JsonObject)live(project)[index_of(project, name)]!;
      list.change(project, () => one.put(VALUES, values.Count > 0 ? new JsonArray(values) : null));
   }

   /// <summary>Renames a value of a field; what names it follows.</summary>
   /// <returns>How many places did.</returns>
   public static int rename_value(BattleProject project, string name, string old, string value)
   {
      int at = index_of(project, name);
      JsonObject one = (JsonObject)live(project)[at]!;
      List<string> names = one.texts(VALUES);
      value = value.Trim();
      check_named(old, name, names);

      if (value.Length == 0 || value != old && names.Contains(value))
      {
         throw new DocumentError($"a value name of its own, got {JsonText.repr(value)}");
      }

      int count = 0;
      list.change(project, () =>
      {
         one[VALUES] = new JsonArray(one.array(VALUES)!.Select(given => given is string text && text == old ? value
                                                                  : given));
         List<string> found = [];
         one.follow(DEFAULT, old, value, "", found);

         foreach (JsonObject species in project.battle.data.objects(SPECIES))
         {
            species.child(OWN).follow(name, old, value, "", found);
         }

         count = found.Count + CombineWords.follow_field_value(project.merged(), name, old, value).Count;
      });
      return count;
   }

   private static List<string> in_logic(BattleProject project, string name)
   {
      return LogicReferences.per_owner(LogicReferences.follow(project, logic_lists, name));
   }

   private static JsonArray live(BattleProject project) => project.data_of(KEY).array_or_new(KEY);

   private static JsonObject species_entry(BattleProject project, string species)
   {
      return project.battle.data.named(SPECIES, species) ??
         throw new DocumentError($"no species {JsonText.repr(species)}");
   }

   private static int index_of(BattleProject project, string name)
   {
      int at = names(project).IndexOf(name);
      return at >= 0 ? at : throw new DocumentError(
         $"no species field {JsonText.repr(name)} (fields: {NamedList.or_none(names(project))})");
   }

   private static string check_name(BattleProject project, string name, string? current)
   {
      name = name.Trim();
      return !Checks.is_identifier(name)
         ? throw new DocumentError($"a species field's name is a lower-case identifier (got {JsonText.repr(name)})")
         : name != current && names(project).Contains(name)
            ? throw new DocumentError($"there is already a species field {JsonText.repr(name)}") : name;
   }

   private static void check_width(long width)
   {
      if (width is < 1 or > SpeciesCompiler.MAX_FIELD_BITS)
      {
         throw new DocumentError($"a species field is 1 to {SpeciesCompiler.MAX_FIELD_BITS} bits wide, got {width}");
      }
   }

   private static object? check_value(object? value, object? width, string what)
   {
      return value is string || value is long number && number >= 0 && number <= top_of(width) ? value
         : throw new DocumentError($"{what}: 0 to {top_of(width)} ({StructureWords.shown(width)} bits), got " +
                                   JsonText.repr(value));
   }

   private static void check_named(string value, string name, List<string> names)
   {
      if (!names.Contains(value))
      {
         throw new DocumentError($"{JsonText.repr(value)} is not a value of {JsonText.repr(name)} (" +
                                 $"{(names.Count > 0 ? string.Join(", ", names) : "none named")})");
      }
   }
}
