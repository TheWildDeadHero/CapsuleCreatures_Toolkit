using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The result rules of a combination method.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class CombineRulePart(BattlePanel panel)
{
   private const string SET = "Combination rule";
   private const string TABLE = "table";
   private const string RECIPE_TITLE = "Add recipe";

   private readonly RowPart rows = new(panel, "combination rules");

   private BattleProject project => panel.project;

   /// <summary>The rules.</summary>
   public Column node(BattleProject battle, string method, JsonObject one)
   {
      List<JsonObject> rules = CombineWords.rules(one);
      int? now = rows.picked(rules.Count);
      return Fields.column(
         Fields.choice("Results", CombineCompiler.RESULT_CHOOSERS, Combination.chooser_of(one),
                       who => panel.edit(SET, () => Combination.set_result_chooser(project, method, who))) with
         {
            tip = "first: the first rule that matches gives the result; player: a menu of every match; random: a " +
                  "draw by weight; best: the highest weight",
         },
         rows.node(
            [new TableColumn("#"), new TableColumn("Rule")],
            rules.Select(IReadOnlyList<TableCell> (rule, i) => [$"{i}", CombineRules.describe(rule)]),
            new RowActions
            {
               remove = index => panel.edit("Remove combination rule",
                                            () => CombineRules.remove(project, method, index)),
               move = (index, by) => panel.edit("Move combination rule",
                                                () => CombineRules.move(project, method, index, by)),
               more = index =>
               [
                  new Button("Recipe...", () => panel.start(() => add_recipe(battle, method, index)))
                  {
                     tip = "Inputs (species, any, FIELD=VALUE, type=TYPE, item=ITEM, when=CONDITION) give a species",
                  },
                  new Button("Table...", () => panel.ask_one(
                     "Add table rule", "Table:", CombineWords.tables(one).Select(table => table.name).ToList(),
                     table => add(method, index, new JsonObject { [TABLE] = table })))
                  { tip = "A table's group, a member picked" },
                  new Button("Expression...", () => panel.ask_name(
                     "Add expression rule", "", text => add(method, index, new JsonObject
                     {
                        [CombineRules.EXPRESSION] = text,
                     }), "Species (e.g. first.species):")) { tip = "A species index expression" },
               ],
            }),
         now is int at ? form(battle, method, at, rules[at], Combination.offers_results(one)) : null);
   }

   private void add(string method, int? after, JsonObject rule)
   {
      int? at = after + 1;

      if (panel.edit("Add combination rule", () => CombineRules.add(project, method, rule, at)) && at is int row)
      {
         rows.pick(row);
         panel.refresh();
      }
   }

   private async Task add_recipe(BattleProject battle, string method, int? after)
   {
      if (await panel.host.ask_text(RECIPE_TITLE, "Inputs (comma separated: species, any, FIELD=VALUE, type=TYPE, " +
                                                  "item=ITEM or when=CONDITION):") is not string text)
      {
         return;
      }

      JsonArray recipe = CombineRules.read_recipe(text);
      List<string> species = battle.battle.data.names(BattleKinds.SPECIES);

      if (await panel.host.ask_choice(RECIPE_TITLE, "Gives:", species) is int index)
      {
         add(method, after, new JsonObject
         {
            [CombineWords.RECIPE] = recipe, [CombineWords.RESULT] = species[index],
         });
      }
   }

   private Column form(BattleProject battle, string method, int index, JsonObject rule, bool offers)
   {
      void set(string part, object? value) => panel.edit(SET,
                                                         () => CombineRules.set(project, method, index, part, value));

      JsonObject? chance = rule.child(CombineRules.CHANCE);
      long out_of = chance?.integer(CombineRules.OUT_OF, CombineCompiler.DEFAULT_OUT_OF) ??
         CombineCompiler.DEFAULT_OUT_OF;
      string kind = CombineRules.kind_of(rule);
      return Fields.column(
         kind switch
         {
            CombineWords.RECIPE => Fields.row(
               new TextField("Recipe", CombineRules.recipe_text(rule),
                             text => panel.edit(SET, () => CombineRules.set(
                                project, method, index, CombineWords.RECIPE, CombineRules.read_recipe(text)))),
               Fields.choice("Gives", battle.battle.data.names(BattleKinds.SPECIES), rule.text(CombineWords.RESULT),
                             species => set(CombineWords.RESULT, species))),
            CombineRules.EXPRESSION => Fields.expression("Species", rule.get(CombineRules.EXPRESSION),
                                                         text => set(CombineRules.EXPRESSION, text)),
            _ => null,
         },
         Fields.expression("When", rule.get(CombineWords.WHEN), text => set(CombineWords.WHEN, text)) with
         { placeholder = "(always)" },
         Fields.row(
            Fields.expression("Chance", chance?.get(CombineWords.VALUE), text => panel.edit(
               SET, () => CombineRules.set_chance(project, method, index, text, out_of))) with
            { placeholder = "(always)" },
            Fields.number("Out of", out_of, 1, Checks.U16_MAX, value => panel.edit(
               SET, () => CombineRules.set_chance(project, method, index,
                                                  Fields.shown(chance!.get(CombineWords.VALUE)), value))) with
            { enabled = chance is not null }),
         offers ? Fields.expression("Weight", rule.get(CombineRules.WEIGHT), text => panel.edit(
            SET, () => CombineRules.set_weight(project, method, index, text))) with
         {
            placeholder = "(1) e.g. 3, result.level",
            tip = "How much the rule counts when a draw or the highest weight picks (0: it is left out)",
         } : null,
         kind == TABLE ? pick(rule, offers, made => set(CombineWords.PICK, made)) : null);
   }

   private static Column pick(JsonObject rule, bool offers, Action<JsonObject?> set)
   {
      JsonObject now = CombineRules.pick_of(rule);
      List<string> choices = CombineRules.pick_choices(offers);

      void change(string key, string text, string? usual = null)
      {
         JsonObject made = JsonValues.copy_object(now);
         made.put(key, text.Length == 0 || text == usual ? null : text);
         set(made.Count > 0 ? made : null);
      }

      return Fields.column(
         Fields.expression("Pick where", now.get(CombineRules.WHERE), text => change(CombineRules.WHERE, text)) with
         { placeholder = "(any member)" },
         Fields.row(
            new TextField("Pick order", Fields.shown(now.get(CombineWords.ORDER)),
                          text => change(CombineWords.ORDER, text.Trim()))
            { placeholder = $"(the {CombineCompiler.INDEX} order)" },
            Fields.choice("Pick", choices, now.text(CombineRules.CHOOSE) ?? choices[0],
                          text => change(CombineRules.CHOOSE, text, choices[0])),
            Fields.choice("Else", CombineCompiler.PICK_ELSE,
                          now.text(CombineRules.ELSE) ?? CombineCompiler.PICK_ELSE[0],
                          text => change(CombineRules.ELSE, text, CombineCompiler.PICK_ELSE[0]))));
   }
}
