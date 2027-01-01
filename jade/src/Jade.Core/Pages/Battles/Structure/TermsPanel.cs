using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The game's own words for what the engine names.</summary>
internal sealed class TermsPanel : BattlePanel
{
   private const string NOTE =
      "The game's words for what the engine calls party, trait, passive, ... Editor labels use them, and battle " +
      "texts " +
      "write {@concept} or {@concept:many} for them. Greyed words are the engine's defaults; a plural left out is " +
      "derived by the plural rule.";

   private const string MANY = "many";
   private const int WORD = 1;

   private readonly RowPart words;

   /// <summary>Makes the panel.</summary>
   public TermsPanel(BattlePage page) : base(page) => words = new RowPart(this, "terms");

   /// <inheritdoc/>
   public override string id => "terms";

   /// <inheritdoc/>
   public override string title => "Terms";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<KeyValuePair<string, TermWords>> all = Terms.all(battle).ToList();
      IReadOnlyList<string> rules = BattleMessages.PLURAL_RULES;
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         Fields.choice("Plurals left out:", rules, Terms.rule(battle) ?? rules[0],
                       rule => edit("Plural rule", () => Terms.set_rule(project, rule == rules[0] ? null : rule))),
         words.node(
            [new TableColumn("Concept"), new TableColumn("Word", CellKind.Text),
             new TableColumn("Plural", CellKind.Text),
             new TableColumn("")],
            all.Select(one => cells(battle, one.Key, one.Value)),
            new RowActions
            {
               commit = (row, column, text) => change(battle, all[row].Key, all[row].Value, column, text.Trim()),
               more = row => [new Button("Reset to default",
                                         () => edit("Reset terms", () => Terms.set(project, all[row!.Value].Key, null)))
               {
                  tip = "The selected concept uses the engine's words again",
                  enabled = row is int at && Terms.is_own(battle, all[at].Key),
               }],
            })));
   }

   private static IReadOnlyList<TableCell> cells(BattleProject battle, string concept, TermWords shown)
   {
      bool is_own = Terms.is_own(battle, concept);
      bool has_many = own_plural(battle, concept);
      return
      [
         concept, new TableCell(shown.one) { style = is_own ? TextStyle.Normal : TextStyle.Muted },
         new TableCell(shown.many) { style = has_many ? TextStyle.Normal : TextStyle.Muted },
         new TableCell(is_own ? "game word" + (has_many ? "" : ", plural derived") : "engine default")
         { style = TextStyle.Muted },
      ];
   }

   private static bool own_plural(BattleProject battle, string concept)
   {
      return battle.data_of(Terms.KEY).child(Terms.KEY)?.child(concept)?.ContainsKey(MANY) == true;
   }

   private void change(BattleProject battle, string concept, TermWords shown, int column, string text)
   {
      string one = column == WORD ? text : shown.one;

      if (one.Length == 0)
      {
         report("A word can't be empty (Reset to default gives the engine's word back).");
         return;
      }

      // A plural that the compiler makes itself is not written; it follows a new word.
      string? many = column == WORD ? own_plural(battle, concept) ? shown.many : null : text;
      many = many?.Length > 0 && many != Terms.plural_of(battle, one) ? many : null;
      edit("Term " + concept, () => Terms.set(project, concept, one, many));
   }
}
