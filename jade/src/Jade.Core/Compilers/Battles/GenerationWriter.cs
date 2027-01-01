using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Battles.GenerationCompiler;

namespace Jade.Core.Compilers.Battles;

/// <summary>Writes how new records are filled, and the species' fields, as C++.</summary>
internal static class GenerationWriter
{
   /// <summary>The entries' table.</summary>
   public static List<string> write(IReadOnlyList<GenerationEntry> entries)
   {
      IEnumerable<string> rows = entries.Select(
         one => $"    {{{one.value}u, {one.span}u, {one.id}, {one.kind_id}, {one.count}, {one.derived}}},   " +
            $"// {one.role}: {one.kind}");
      return ["const GenData kGeneration[] = {", .. rows.DefaultIfEmpty("    {0u, 0u, 0, 0, 0, 0},"), "};"];
   }

   /// <summary>The species' fields and the functions that read them.</summary>
   /// <param name="species">The species.</param>
   /// <param name="fields">The fields.</param>
   /// <param name="entries">The generation, whose formulas may read them.</param>
   /// <param name="logic_reads">Whether logic reads them.</param>
   public static List<string> write_fields(IReadOnlyList<SpeciesInfo> species, IReadOnlyList<SpeciesField> fields,
                                           IReadOnlyList<GenerationEntry> entries, bool logic_reads)
   {
      bool derived = entries.Any(one => one.formula?.inputs.Any(is_field) == true);
      List<string> reader =
      [
         "/// A species field of a species (effect logic's `species_field(NAME)`).",
         "/// @param species  species index", "/// @param field    species_fields index", "/// @return the value",
         "int32_t species_field_of(int32_t species, int32_t field) {",
      ];

      if (fields.Count == 0 || !(derived || logic_reads))
      {
         return
         [
            .. reader, "    (void)species;", "    (void)field;", "    return 0;   // no species field is read", "}", "",
         ];
      }

      long most = fields.Max(field => field.max);
      string type = most <= Checks.U8_MAX ? "uint8_t" : most <= HALF_MASK ? "uint16_t" : "uint32_t";
      string usual = string.Join(", ", fields.Select(field => field.usual));
      List<string> lines =
      [
         "namespace {", "", "/// Number of species fields (structure species_fields).",
         $"constexpr int kSpeciesFieldCount = {fields.Count};",
         "/// Each species' fields (rows: the species in key order; columns: species_fields).",
         $"constexpr {type} kSpeciesFields[][kSpeciesFieldCount] = {{",
         .. species.Select(one => $"    {{{string.Join(", ", fields.Select(field => one.fields[field.name]))}}},   " +
                              $"// {one.name}").DefaultIfEmpty($"    {{{usual}}},"),
         "};", "/// Each species field's value for a record whose species is not in the data.",
         $"constexpr {type} kSpeciesFieldDefaults[kSpeciesFieldCount] = {{{usual}}};", "",
      ];

      if (derived)
      {
         lines.AddRange([
            "/// A species field of a record's species (its default when the data has no such species).",
            "/// @param rec    the record (its species_key role)", "/// @param field  species_fields index",
            "/// @return the value", "int32_t species_field(const monster::Record& rec, int field) {",
            "    const uint16_t sp = battle::find_species(AssetKey{monster::get(rec, monster::Role::SpeciesKey)});",
            $"    return static_cast<int32_t>(sp < {species.Count} ? kSpeciesFields[sp][field] : " +
            "kSpeciesFieldDefaults[field]);",
            "}", "",
         ]);
      }

      return
      [
         .. lines, "} // namespace", "", .. reader,
         "    if (field < 0 || field >= kSpeciesFieldCount) { return 0; }",
         $"    return static_cast<int32_t>(species >= 0 && species < {species.Count} ? " +
         $"kSpeciesFields[species][field] : " +
         "kSpeciesFieldDefaults[field]);",
         "}", "",
      ];
   }

   /// <summary>The function that computes the derived roles.</summary>
   public static List<string> write_formulas(IReadOnlyList<GenerationEntry> entries, RecordLayout layout,
                                             IReadOnlyList<SpeciesField> fields)
   {
      const string HEAD = "int32_t derive(int32_t index, int32_t element, const monster::Record& rec) {";
      List<GenerationEntry> derived = entries.Where(one => one.formula is not null).ToList();

      if (derived.Count == 0)
      {
         return [HEAD, "    (void)index;", "    (void)element;", "    (void)rec;", "    return 0;", "}"];
      }

      List<string> lines = [HEAD, "    switch (index) {"];
      Dictionary<string, string> names = names_of(layout, fields);

      foreach (GenerationEntry one in derived)
      {
         Formula formula = one.formula!;
         lines.Add($"    case {one.derived}: {{   // {one.role} = {formula.expr}");

         if (!formula.inputs.Contains(ELEMENT))
         {
            lines.Add("        (void)element;");
         }

         lines.Add($"        return rules::clamp32({FormulaCode.of(formula.tree, formula.constants, names)}, " +
                   $"int32_t{{{formula.range.low}}}, int32_t{{{formula.range.high}}});");
         lines.Add("    }");
      }

      return
      [
         .. lines, "    default:", "        (void)element;", "        (void)rec;", "        return 0;", "    }", "}",
      ];
   }

   private static bool is_field(string name) => name.StartsWith(SPECIES_PREFIX, StringComparison.Ordinal);

   private static Dictionary<string, string> names_of(RecordLayout layout, IReadOnlyList<SpeciesField> fields)
   {
      Dictionary<string, string> names = inputs_of(layout).ToDictionary(one => one.Key, one =>
      {
         string get = $"monster::get(rec, monster::RoleId{{{one.Value.id}}}, 0)";
         return one.Value.is_half
            ? $"static_cast<int32_t>(({get} >> {one.Value.shift}) & 0x{one.Value.mask:X}u)"
            : $"static_cast<int32_t>({get})";
      });

      foreach ((int i, SpeciesField field) in fields.Index())
      {
         names[SPECIES_PREFIX + field.name] = $"species_field(rec, {i})";
      }

      return names;
   }
}
