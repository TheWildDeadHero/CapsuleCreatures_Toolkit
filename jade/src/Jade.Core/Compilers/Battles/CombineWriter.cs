using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Battles.Checks;
using static Jade.Core.Compilers.Battles.CombineCompiler;

namespace Jade.Core.Compilers.Battles;

/// <summary>Writes the combination methods, eggs and nurseries as C++.</summary>
internal static class CombineWriter
{
   private const string END = "};";

   /// <summary>The functions and tables.</summary>
   public static List<string> write(CombineInfo combine)
   {
      IReadOnlyList<CombineMethod> methods = combine.methods;
      List<string> lists = write_lists(methods, out List<string> texts);
      (List<string> egg_name, string eggs) = write_eggs(combine);
      IReadOnlyList<NurseryInfo> nurseries = combine.nurseries;
      return
      [
         "namespace capsule::rules {", "",
         "/// A combination expression's value (generated from the combine methods).",
         "int32_t combine_value(int32_t expr, const combine::ValueInputs& in) {", .. values(combine.expressions), "}",
            "",
         "} // namespace capsule::rules", "", "namespace capsule::combine {", "", "namespace {", "", .. slots(methods),
         .. matchers(methods), .. tables(methods), .. rules(methods),
         .. methods.Select((method, i) => InventoryWriter.codes($"kLabel{i}", method.label)), .. texts, .. lists,
         .. rows_of_methods(methods), .. moves(combine), .. egg_name, .. write_nurseries(nurseries), "",
         "} // namespace", "",
         $"static_assert({methods.Count} <= kMaxMethods, \"more combination methods than the engine holds\");",
         "const CombineData kCombine = {",
         "    kMethods, kSlots, kRules, kMatchers, kTables, kCells, kMoveFirst, kMoves, kBase, kItems, " +
         $"{combine.first_stages.Count}, {methods.Count},",
         $"    {eggs},",
         $"    {(nurseries.Count > 0 ? "kNurseries, kNurseryOwn" : "nullptr, nullptr")}, {nurseries.Count},",
         $"    {(lists.Count > 0 ? "kLists" : "nullptr")}", END, "", "} // namespace capsule::combine", "",
      ];
   }

   /// <summary>The names' numbers.</summary>
   public static List<string> write_ids(CombineInfo combine)
   {
      List<string> lines = [];

      if (combine.methods.Count > 0)
      {
         lines.AddRange(combine.methods.Select(
            (method, i) => $"inline constexpr uint8_t COMBINE_METHOD_{ident(method.name)} = {i};   " +
               $"///< Combination method {method.record.label}."));
         lines.Add($"inline constexpr int NUM_COMBINE_METHODS = {combine.methods.Count};");
         lines.Add("");
      }

      if (combine.nurseries.Count == 0)
      {
         return lines;
      }

      lines.Add($"inline constexpr uint8_t NURSERY_SLOTS = {combine.nurseries[0].slots};   ///< The nursery's slots.");

      if (combine.has_named_nurseries)
      {
         lines.AddRange(combine.nurseries.Select(
            (one, i) => $"inline constexpr uint8_t NURSERY_{ident(one.name)} = {i};   ///< Nursery {one.name} " +
               $"({one.slots} slots)."));
         lines.Add($"inline constexpr int NUM_NURSERIES = {combine.nurseries.Count};");
      }

      return [.. lines, ""];
   }

   private static List<string> values(List<ValueExpression> expressions)
   {
      return expressions.Count == 0
         ? ["    (void)expr;", "    (void)in;", "    return 0;   // no combination expressions"]
         :
         [
            "    switch (expr) {",
            .. expressions.SelectMany((one, i) => new[]
            {
               $"    case {i}:   // {one.owner}: {one.expr}",
               $"        return {FormulaCode.of(one.tree, one.constants, one.codes)};",
            }),
            "    default:", "        (void)in;", "        return 0;", "    }",
         ];
   }

   private static string joined(IEnumerable<int> numbers, string missing = "")
   {
      string text = string.Join(", ", numbers);
      return text.Length > 0 ? text : missing;
   }

   private static List<string> slots(IReadOnlyList<CombineMethod> methods)
   {
      List<string> lines = ["const SlotData kSlots[] = {"];
      List<int> items = [];

      foreach (CombineMethod method in methods)
      {
         foreach ((int i, CombineSlot slot) in method.slots.Index())
         {
            lines.Add($"    {{0x{slot.condition:X4}, 0x{slot.quantity:X4}, {items.Count}, {slot.items.Count}, " +
                      $"static_cast<SlotKind>({(slot.takes_item ? 1 : 0)}), " +
                      $"static_cast<Afterwards>({position(SLOT_AFTERWARDS, slot.afterwards)}), " +
                      $"0x{method.record.places[i] ?? NONE8:X2}, 0}},   // {method.name}.{method.record.roles[i]}");
            items.AddRange(slot.items);
         }
      }

      if (methods.Count == 0)
      {
         lines.Add("    {0xFFFF, 0xFFFF, 0, 0, SlotKind::Record, Afterwards::Kept, 0, 0},");
      }

      return [.. lines, END, $"const uint16_t kItems[] = {{{joined(items, "0")}}};"];
   }

   private static List<string> matchers(IReadOnlyList<CombineMethod> methods)
   {
      return
      [
         "const MatcherData kMatchers[] = {",
         .. (from method in methods
             from rule in method.rules
             from one in rule.matchers
             select $"    {{static_cast<MatcherKind>({position(MATCHER_KINDS, one.kind)}), 0x{one.field:X2}, " +
                $"{one.value}}},   // {method.name} -> {rule.result_name}").DefaultIfEmpty(
            "    {MatcherKind::Species, 0, 0},"),
         END,
      ];
   }

   private static List<string> tables(IReadOnlyList<CombineMethod> methods)
   {
      List<string> cells = [];
      List<string> rows = [];

      foreach ((CombineMethod method, CombineTable table) in methods.SelectMany(
                  method => method.tables.Select(table => (method, table))))
      {
         string comment = $"   // {method.name}.{table.name}";
         rows.Add($"    {{{cells.Count}, {table.cells.Count}, static_cast<KeyKind>({(table.key == TYPE ? 1 : 0)}), " +
                  $"0x{table.field:X2}, {table.first}, {table.second}, {(table.is_symmetric ? 1 : 0)}, {{0, 0, 0}}}}," +
                  comment);
         cells.AddRange(table.cells.Select(cell => $"    {{{cell.a}, {cell.b}, {cell.value}, 0}},{comment}"));
      }

      return
      [
         "const CellData kCells[] = {", .. cells.DefaultIfEmpty("    {0, 0, 0, 0},"), END,
            "const TableData kTables[] = {",
         .. rows.DefaultIfEmpty("    {0, 0, KeyKind::Field, 0, 0, 1, 1, {0, 0, 0}},"), END,
      ];
   }

   private static List<string> rules(IReadOnlyList<CombineMethod> methods)
   {
      List<string> lines = ["const RuleData kRules[] = {"];
      int first_matcher = 0;
      int first_table = 0;

      foreach (CombineMethod method in methods)
      {
         foreach (CombineRule rule in method.rules)
         {
            CombinePick pick = rule.pick ?? new CombinePick(rule.expression, NONE8, PICK_CHOICES[0], PICK_ELSE[0]);
            int first = rule.pick is not null ? first_table + rule.table : rule.matchers.Count > 0 ? first_matcher : 0;
            lines.Add($"    {{0x{rule.when:X4}, 0x{pick.condition:X4}, {first}, 0x{rule.result:X4}, " +
                      $"0x{rule.chance:X4}, {rule.out_of}, static_cast<RuleKind>({position(RULE_KINDS, rule.kind)}), " +
                      $"{rule.matchers.Count}, 0x{pick.order:X2}, " +
                      $"static_cast<PickChoose>({position(PICK_CHOICES, pick.choose)}), " +
                      $"static_cast<PickElse>({position(PICK_ELSE, pick.other)}), 0, 0x{rule.weight:X4}}},   " +
                      $"// {method.name} {rule.kind}");
            first_matcher += rule.matchers.Count;
         }

         first_table += method.tables.Count;
      }

      if (lines.Count == 1)
      {
         lines.Add("    {0xFFFF, 0xFFFF, 0, 0xFFFF, 0xFFFF, 1, RuleKind::Recipe, 0, 0xFF, PickChoose::First, " +
                   "PickElse::None, 0, 0xFFFF},");
      }

      return [.. lines, END];
   }

   private static List<string> write_lists(IReadOnlyList<CombineMethod> methods, out List<string> texts)
   {
      List<string> rows = [];
      texts = [];

      foreach ((CombineMethod method, int index, CombineList list) in methods.SelectMany(
                  method => method.lists.Select((list, i) => (method, i, list))))
      {
         string names = "nullptr";

         if (list.name_codes.Count > 0)
         {
            string text = $"kNames{rows.Count}Text";
            names = $"kNames{rows.Count}";
            texts.AddRange(list.name_codes.Select((codes, i) => InventoryWriter.codes($"{text}{i}", codes)));
            texts.Add($"const text::Code* const {names}[] = " +
                      $"{{{string.Join(", ", list.name_codes.Select((_, i) => $"{text}{i}"))}}};");
         }

         int flags = (list.fill ? 1 : 0) | (list.amounts is not null || list.by_place ? PAIR : 0);
         rows.Add($"    {{{names}, 0x{list.amount:X4}, {list.name_codes.Count}, 0x{list.role_id:X2}, " +
                  $"0x{list.amounts_id:X2}, 0x{list.from_place:X2}, {list.limit}, " +
                  $"static_cast<Chooser>({position(CHOOSERS, list.chooser)}), " +
                  $"static_cast<ListEntries>({(list.by_place ? 1 : 0)}), " +
                  $"static_cast<ListNames>({position(CombineLists.LIST_NAMES, list.name_kind)}), {flags}}},   " +
                  $"// {method.name} list {index}: {list.role}");
      }

      return rows.Count > 0 ? ["const ListData kLists[] = {", .. rows, END] : [];
   }

   private static List<string> rows_of_methods(IReadOnlyList<CombineMethod> methods)
   {
      List<string> lines = ["const MethodData kMethods[] = {"];
      int slot = 0;
      int rule = 0;
      int list = 0;

      foreach ((int i, CombineMethod method) in methods.Index())
      {
         MethodRecord record = method.record;
         CombineMoves moves = method.moves;
         IEnumerable<string> sources = moves.sources.Select(
            one => $"{{static_cast<MoveSource>({position(CombineLists.MOVE_SOURCES, one.kind)}), {one.limit}, " +
               $"{(one.is_on ? 1 : 0) | (one.takes_all ? PAIR : 0)}, 0x{one.from_place:X2}}}").Concat(
            Enumerable.Repeat("{MoveSource::Known, 0, 0, 0xFF}", CombineLists.MAX_SOURCES - moves.sources.Count));
         lines.Add($"    {{kLabel{i}, {slot}, {rule}, 0x{method.odds:X4}, 0x{method.fee:X4}, 0x{method.level:X4}, " +
                   $"{method.rules.Count}, static_cast<MethodKind>({position(KINDS, record.kind)}), " +
                   $"static_cast<Delivery>({position(DELIVERIES, method.delivery)}), " +
                   $"static_cast<Afterwards>({position(AFTERWARDS, method.afterwards)}), " +
                   $"static_cast<Chooser>({position(CHOOSERS, moves.chooser)}), {record.min}, {record.max}, " +
                   $"{moves.limit}, {moves.sources.Count}, {method.flags}, " +
                   $"static_cast<HeldItems>({position(HELD_ITEMS, method.held_items)}), " +
                   $"static_cast<ResultChooser>({position(RESULT_CHOOSERS, method.result_chooser)}), " +
                   $"{{{string.Join(", ", sources)}}}, " +
                   $"{{{string.Join(", ", method.messages.Select(message => $"0x{message:X2}"))}}}, " +
                   $"{method.cycle_steps}, {list}, {method.lists.Count}}},   // {method.name}");
         slot += method.slots.Count;
         rule += method.rules.Count;
         list += method.lists.Count;
      }

      if (methods.Count == 0)
      {
         lines.Add("    {nullptr, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0, MethodKind::Immediate, Delivery::Immediate, " +
                   "Afterwards::Kept, Chooser::Ordered, 2, 2, 1, 0, 0, HeldItems::Lost, ResultChooser::First, {}, " +
                   "{}, " +
                   "0, 0, 0},");
      }

      return [.. lines, END];
   }

   private static List<string> moves(CombineInfo combine)
   {
      List<int> first = [0];

      foreach (List<int> own in combine.moves)
      {
         first.Add(first[^1] + own.Count);
      }

      return
      [
         $"const uint16_t kMoveFirst[] = {{{joined(first)}}};",
         $"const uint16_t kMoves[] = {{{joined(combine.moves.SelectMany(own => own), "0")}}};",
         $"const uint16_t kBase[] = {{{joined(combine.first_stages, "0")}}};",
      ];
   }

   private static (List<string> name, string row) write_eggs(CombineInfo combine)
   {
      return combine.eggs is not EggInfo eggs
         ? ([], "{nullptr, 0, 0, 0, monster::kNoRole, monster::kNoRole, kNoField, kNoField, kNoStepEffect, " +
               $"{combine.transfer_flags}}}")
         : ([InventoryWriter.codes("kEggName", eggs.name)],
            $"{{kEggName, 0x{eggs.sprite:X8}u, 0x{eggs.field_actions:X8}u, 0x{eggs.step_effects:X8}u, {eggs.role}, " +
            $"{eggs.counter}, {eggs.cycles_field}, 0x{eggs.sprite_field:X2}, {eggs.step_effect}, {eggs.flags}}}");
   }

   private static List<string> write_nurseries(IReadOnlyList<NurseryInfo> nurseries)
   {
      return nurseries.Count == 0
         ? []
         :
         [
            "const NurseryData kNurseries[] = {",
            .. nurseries.Select(one => $"    {{{one.odds_scale}, {one.slots}, {one.method}, {one.check}, " +
                                       $"{one.flags}, " +
                                   $"{{0, 0}}}},   // {one.name}"),
            END, "const NurseryOwnData kNurseryOwn[] = {",
            .. nurseries.Select(one => $"    {{0x{one.key:X8}u, 0x{one.gain:X4}, 0x{one.fee:X4}}},   // {one.name}"),
               END,
            $"static_assert({nurseries.Count} <= kMaxNurseries, \"more nurseries than the engine holds\");",
         ];
   }
}
