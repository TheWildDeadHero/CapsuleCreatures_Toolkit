using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>One list of rules of an AI profile, with the numbers of the picked rule.</summary>
/// <param name="panel">The panel it is on.</param>
/// <param name="list">The list.</param>
/// <param name="title">What it is called.</param>
internal sealed class AiRulesPart(BattlePanel panel, string list, string title)
{
   private const string DEFAULT_MARK = " (default)";
   private readonly RowPart rows = new(panel, title);
   private string? kind;

   /// <summary>The rules of a profile.</summary>
   public Node node(BattleProject battle, string profile)
   {
      List<AiRuleRow> rules = AiEdits.rules(battle, profile, list);
      List<string> kinds = AiEdits.kinds_of(list).Keys.ToList();
      kind = kind is not null && kinds.Contains(kind) ? kind : kinds[0];
      int? now = rows.picked(rules.Count);
      return Fields.group(title,
         rows.node([new TableColumn("#"), new TableColumn("Rule"), new TableColumn("Numbers")],
                   rules.Select(IReadOnlyList<TableCell> (one) => [$"{one.index}", one.rule, numbers_of(one)]),
                   new RowActions
                   {
                      remove = at => panel.edit("Remove AI rule", () => AiEdits.remove_rule(battle, profile, list, at)),
                      move = (at, by) => panel.edit("Move AI rule",
                                                    () => AiEdits.move_rule(battle, profile, list, at, by)),
                      more = _ => [Choice.of(null, kinds, kind, name =>
                                   {
                                      kind = name;
                                      panel.refresh();
                                   }) with { key = $"{list} kind" },
                                   new Button("Add", () => add(battle, profile, now))
                                   {
                                      key = $"add {list}", tip = "Add the rule after the selected one",
                                   }],
                   }),
         now is int at ? fields(battle, profile, rules[at]) : null);
   }

   private static string numbers_of(AiRuleRow rule)
   {
      string numbers = string.Join(", ", rule.numbers.Where(one => one.Value is not null).Select(
         one => $"{one.Key} {one.Value}{(rule.stated.Contains(one.Key) ? "" : DEFAULT_MARK)}"));
      return rule.item is null ? numbers : numbers.Length > 0 ? $"{rule.item}; {numbers}" : rule.item;
   }

   private void add(BattleProject battle, string profile, int? now)
   {
      int place = now + 1 ?? 0;

      if (panel.edit("Add AI rule", () => AiEdits.add_rule(battle, profile, list, kind!, null, place)))
      {
         rows.pick(place);
         panel.refresh();
      }
   }

   private Row fields(BattleProject battle, string profile, AiRuleRow rule)
   {
      List<Node> made = [];

      if (list == AiEdits.ITEMS)
      {
         made.Add(Fields.choice("item", AiEdits.item_choices(battle), rule.item, item => panel.edit(
            "Set AI rule item", () => AiEdits.set_item(battle, profile, rule.index, item))));
      }

      foreach (AiArgument one in AiEdits.kinds_of(list).GetValueOrDefault(rule.rule) ?? [])
      {
         made.Add(Fields.optional(one.key, rule.stated.Contains(one.key) ? rule.numbers[one.key] : null, one.lowest,
                                  one.highest, value => set(battle, profile, rule, one.key, value),
                                  one.usual is int usual ? $"{usual}{DEFAULT_MARK}" : "not used") with
         {
            tip = $"{one.lowest} to {one.highest}; " +
                  (one.usual is int given ? $"the engine's default {given}" : "none stated: not used"),
         });
      }

      return Fields.row(made);
   }

   private void set(BattleProject battle, string profile, AiRuleRow rule, string key, long? value)
   {
      panel.edit("Set AI rule", () => AiEdits.set_number(battle, profile, list, rule.index, key, value));
   }
}
