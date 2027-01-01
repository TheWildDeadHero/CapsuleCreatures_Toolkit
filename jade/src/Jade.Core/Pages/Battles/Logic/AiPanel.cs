using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Compilers.Effects;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>How the battle's opponents choose: profiles with their rules.</summary>
internal sealed class AiPanel : ContentPanel
{
   private const string DEFAULT_MARK = " (default)";
   private const string HOOK = "ai_score";

   private const string NOTE =
      "An AI party names a profile (Content > Parties); a party naming none, a party of records and an unowned one " +
      "use the default profile. The scoring rules run in order for every usable move and target (only a noise rule " +
      "draws); " +
      "the switching rules run once the best move is known, the first that says so switching out. A hook rule runs " +
      "the " +
      "effect hook ai_score of the move, the user's owners and the target's. The item-use rules run last: below_hp " +
      "uses " +
      "the item on the AI's own battler below a share of its HP, hook when the item's own ai_score beats the best " +
      "move by its margin; the party carries the items (Content > Parties).";

   private static readonly OrderedDictionary<string, string> titles = new()
   {
      [AiEdits.RULES] = "Scoring rules", [AiEdits.SWITCHING] = "Switching rules", [AiEdits.ITEMS] = "Item-use rules",
   };

   private readonly EntryPart profiles;
   private readonly List<AiRulesPart> rules;

   /// <summary>Makes the panel.</summary>
   public AiPanel(BattlePage page) : base(page)
   {
      profiles = new EntryPart(this, "AI profile", AiEdits.names)
      {
         line = (battle, name) => name + (name == AiEdits.default_name(battle) ? DEFAULT_MARK : ""),
         add = (battle, name) => AiEdits.add(battle, name, null, place_after(battle)),
         copy = (battle, old, name) => AiEdits.add(battle, name, old, place_after(battle)),
         rename = (battle, old, name) => AiEdits.rename(battle, old, name), remove = AiEdits.remove,
         move = AiEdits.move,
      };
      rules = titles.Select(one => new AiRulesPart(this, one.Key, one.Value)).ToList();
   }

   /// <inheritdoc/>
   public override string id => "ai";

   /// <inheritdoc/>
   public override string title => "AI";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      HookSpec hook = EffectHooks.find(HOOK)!;
      return new Column(
         Fields.note(NOTE),
         OldAiFlags.parties(battle).Count == 0 ? null : new Button(
            "Migrate AI flags", () => edit("Migrate AI flags", () => OldAiFlags.migrate(project)))
         { tip = "Turn the parties' former AI flags into profiles (tools/battle_ai.py)" },
         profiles.beside(battle, name => form(battle, name)),
         Fields.note($"Hook {hook.name}: {hook.binds}. Verdicts: {string.Join(", ", hook.results.Order())}; pure: " +
                     $"reads, modify and block only."));
   }

   private int? place_after(BattleProject battle)
   {
      return profiles.selected(battle) is string now ? AiEdits.names(battle).IndexOf(now) + 1 : null;
   }

   private Column form(BattleProject battle, string name)
   {
      return Fields.column(
      [
         new Button("Default", () => edit("Default AI profile", () => AiEdits.set_default(project, name)))
         {
            enabled = name != AiEdits.default_name(battle), tip = "The profile of parties naming none",
         },
         .. rules.Select(one => one.node(battle, name)),
         new Label($"{name} is used by: {Fields.listed(AiEdits.users(battle, name), "no party")}") { selectable =
                                                                                                    true },
      ]);
   }
}
