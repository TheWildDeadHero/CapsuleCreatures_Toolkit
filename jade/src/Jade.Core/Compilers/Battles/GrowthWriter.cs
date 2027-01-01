using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Writes the growth rules as C++.</summary>
internal static class GrowthWriter
{

   /// <summary>The functions and tables.</summary>
   public static List<string> write(BattleInfo battle)
   {
      GrowthInfo growth = battle.growth_rules;
      return
      [
         "namespace capsule::rules {", "",
         "/// Whether growth rule @p rule holds (generated from the transformation rules and forms; G4).",
         "bool growth_when(int32_t rule, const growth::WhenInputs& in) {", .. conditions(growth.rules), "}", "",
         "/// The training gain of one stat for one defeated foe (structure training.gain; G4).",
         "int32_t train_gain(int32_t yield, int32_t value, int32_t total, int32_t level) {", .. gain(growth.training),
            "}",
         "", "} // namespace capsule::rules", "", "namespace capsule::growth {", "", "namespace {", "",
         "const TransformRule kTransforms[] = {", .. transforms(growth), "};", .. forms(battle),
         "const SpeciesGrowth kSpeciesGrowth[] = {", .. species(growth), "};",
         "const ContextValue kContexts[] = {", .. contexts(growth.transformation.contexts), "};", "", "} // namespace",
            "",
         .. data(battle), "} // namespace capsule::growth", "",
      ];
   }

   /// <summary>The names' numbers.</summary>
   public static List<string> write_ids(GrowthInfo growth, string source)
   {
      List<string> lines = [];
      HashSet<string> seen = [];

      void add(string name, string type, int value)
      {
         lines.Add(seen.Add(name)
                      ? $"inline constexpr {type} {name} = {value};"
                      : throw new ManifestError($"{source}: two growth names give the identifier {name}"));
      }

      foreach ((int i, string trigger) in GrowthCompiler.TRIGGERS.Index())
      {
         add($"TRIGGER_{ident(trigger)}", "uint8_t", i);
      }

      lines.Add($"inline constexpr int NUM_TRIGGERS = {GrowthCompiler.TRIGGERS.Count};");

      foreach ((int i, ContextValue context) in growth.transformation.contexts.Index())
      {
         add($"CONTEXT_{ident(context.name)}", "uint8_t", i);

         foreach ((int k, string value) in context.values.Index())
         {
            add($"CONTEXT_{ident(context.name)}_{ident(value)}", "int32_t", k);
         }
      }

      lines.Add($"inline constexpr int NUM_CONTEXTS = {growth.transformation.contexts.Count};");

      foreach ((int i, string name) in growth.form_names.Index())
      {
         add($"FORM_{ident(name)}", "uint8_t", i);
      }

      lines.Add($"inline constexpr int NUM_FORM_NAMES = {growth.form_names.Count};");
      lines.Add("");
      return lines;
   }

   /// <summary>Some roles as bits: those of the engine and those of the layout.</summary>
   public static (uint engine, uint custom) role_bits(RecordLayout layout, IEnumerable<string> names)
   {
      uint engine = 0;
      uint custom = 0;

      foreach (string name in names)
      {
         int id = (layout.find(name) ?? layout.find_unstored(name))!.Value.id;

         if (id >= RecordLayout.FIRST_CUSTOM)
         {
            custom |= 1U << (id - RecordLayout.FIRST_CUSTOM);
         }
         else
         {
            engine |= 1U << id;
         }
      }

      return (engine, custom);
   }

   private static List<string> conditions(List<GrowthRule> rules)
   {
      if (rules.Count == 0)
      {
         return ["    (void)rule;", "    (void)in;", "    return false;   // no growth rules"];
      }

      List<string> lines = ["    switch (rule) {"];

      foreach ((int i, GrowthRule rule) in rules.Index())
      {
         lines.Add($"    case {i}:   // {rule.owner}: {rule.expr}");
         lines.Add($"        return {FormulaCode.of(rule.tree, rule.scope.constants, rule.scope.codes)} != 0;");
      }

      return [.. lines, "    default:", "        (void)in;", "        return false;", "    }"];
   }

   private static List<string> gain(TrainingInfo? training)
   {
      return training is null
         ?
         [
            "    (void)yield;", "    (void)value;", "    (void)total;", "    (void)level;",
               "    return 0;   // no training",
         ]
         : [$"    return {FormulaCode.FORMULA_PREFIX}{training.gain}(yield, value, total, level);"];
   }

   private static IEnumerable<string> transforms(GrowthInfo growth)
   {
      return growth.species.SelectMany(one => one.transforms.Select(
         change => $"    {{{change.into}, 0x{change.also:X4}, {change.rule}, 0x{change.triggers:X2}, " +
            $"{(change.takes_item ? 1 : 0)}}},   // {one.name} -> {change.into_name}"))
         .DefaultIfEmpty("    {0, 0, 0, 0, 0},");
   }

   private static List<string> forms(BattleInfo battle)
   {
      List<(int species, FormInfo form)> all =
         battle.growth_rules.species.Index().SelectMany(one =>
                                                        one.Item.forms.Select(form => (one.Index, form))).ToList();
      List<string> lines = all.Select((one, i) => InventoryWriter.codes($"kFormSpeciesName{i}",
                                                                        battle.species[one.species].text)).ToList();
      lines.Add("const FormData kForms[] = {");

      foreach ((int i, (int index, FormInfo form)) in all.Index())
      {
         SpeciesInfo own = battle.species[index];
         lines.Add($"    {{{{kFormSpeciesName{i}, battle::kLearn{index}, AssetKey{{0x{own.key:X8}u}}, " +
                   $"AssetKey{{0x{form.front:X8}u}}, AssetKey{{0x{form.back:X8}u}}, " +
                   $"{{{string.Join(", ", form.base_stats)}}}, {{{string.Join(", ", form.types)}}}, " +
                   $"{{{string.Join(", ", form.passives)}}}, {own.growth}, {own.exp_yield}, {own.learnset.Count}, " +
                   $"0}}, " +
                   $"0x{form.rule ?? NONE16:X4}, {form.name_id}, 0x{form.triggers:X2}}},   // {own.name} {form.name}");
      }

      if (all.Count == 0)
      {
         lines.Add("    {{nullptr, nullptr, AssetKey{0}, AssetKey{0}, AssetKey{0}, {0}, {0}, {0}, 0, 0, 0, 0}, 0, 0, " +
                   "0},");
      }

      lines.Add("};");
      return lines;
   }

   private static List<string> species(GrowthInfo growth)
   {
      List<string> lines = [];
      int transforms = 0;
      int forms = 0;

      foreach (SpeciesGrowth one in growth.species)
      {
         lines.Add($"    {{{transforms}, {forms}, 0x{one.base_rule ?? NONE16:X4}, {one.transforms.Count}, " +
                   $"{one.forms.Count}, 0x{one.base_triggers:X2}, {{0, 0, 0}}}},   // {one.name}");
         transforms += one.transforms.Count;
         forms += one.forms.Count;
      }

      return lines.Count > 0 ? lines : ["    {0, 0, 0xFFFF, 0, 0, 0, {0, 0, 0}},"];
   }

   private static IEnumerable<string> contexts(IReadOnlyList<ContextValue> contexts)
   {
      return contexts.Select(one => $"    {{{one.usual}, {one.range.low}, {one.range.high}, " +
                                $"static_cast<ContextSource>({one.source}), {{0, 0, 0}}}},   // {one.name}")
         .DefaultIfEmpty("    {0, 0, 0, ContextSource::Game, {0, 0, 0}},");
   }

   private static List<string> data(BattleInfo battle)
   {
      GrowthInfo growth = battle.growth_rules;
      TransformationInfo change = growth.transformation;
      string role = change.form_role is int id ? $"monster::RoleId{{0x{id:X2}}}" : "monster::kNoRole";
      (uint engine, uint custom) = role_bits(battle.layout, growth.rederive);
      string training = "{0, 0, {0}, 0, 0xFF}";

      if (growth.training is TrainingInfo own)
      {
         int point = own.point is null ? NONE8 : battle.ruleset.points[own.point].id;
         training = $"{{{own.stat_cap}, {own.total_cap}, {{{string.Join(", ", own.yields)}}}, 1, 0x{point:X2}}}";
      }

      return
      [
         $"static_assert({change.contexts.Count} <= kMaxContextValues, \"more context values than the engine holds\");",
         "const GrowthData kGrowth = {",
         $"    kTransforms, kForms, kSpeciesGrowth, kContexts, {growth.species.Sum(one => one.transforms.Count)}, " +
         $"{growth.species.Sum(one => one.forms.Count)}, {growth.species.Count}, 0x{growth.blocked ?? NONE16:X4},",
         $"    {{0x{engine:X8}u, 0x{custom:X8}u}}, {role}, {change.contexts.Count}, 0x{change.cancel:X2}, " +
         $"{(change.learn ? 1 : 0)},",
         $"    {training}", "};", "",
      ];
   }
}
