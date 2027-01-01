using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The states of battlers, sides and the field, and the weathers.</summary>
internal sealed class ConditionsPanel : BattlePanel
{
   private const string NOTE =
      "A record keeps what the engine stores; its fields are templates the compiler turns into effect code (the " +
      "record's own logic: Logic...). Texts take the placeholders their kind allows and {@term} words.";

   private readonly Dictionary<string, EntryPart> lists;
   private readonly Dictionary<string, HandlersPart> handlers;
   private readonly TextsPart texts;
   private readonly ConditionFields fields;
   private string kind = ConditionKind.STATUS;

   /// <summary>Makes the panel.</summary>
   public ConditionsPanel(BattlePage page) : base(page)
   {
      lists = ConditionKind.ALL.ToDictionary(one => one.name, one => entries_of(one.name));
      handlers = ConditionKind.ALL.ToDictionary(one => one.name, one => new HandlersPart(this, one.list));
      texts = new TextsPart(this, "condition texts");
      fields = new ConditionFields(this);
   }

   /// <inheritdoc/>
   public override string id => "conditions";

   /// <inheritdoc/>
   public override string title => "Conditions";

   /// <summary>Shows a condition.</summary>
   public void pick(string of, string name)
   {
      kind = of;
      lists[of].pick(name);
      refresh();
   }

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(
         Fields.note(NOTE), budget(battle),
         new Tabs(ConditionKind.ALL.Select(one => new Tab(one.name, title_of(one.name))).ToList(), kind, picked =>
         {
            kind = picked;
            refresh();
         }, lists[kind].beside(battle, name => form(battle, name))) { weight = 1, key = "kinds" });
   }

   private string title_of(string of) => of switch
   {
      ConditionKind.STATUS => word("status", true),
      ConditionKind.WEATHER => word("weather", true),
      ConditionKind.VOLATILE => "Volatiles",
      ConditionKind.SIDE => "Side conditions",
      _ => "Field conditions",
   };

   private static Row budget(BattleProject battle)
   {
      return new Row([.. Conditions.budget(battle).Select(one => new Label(
         one.text, one.used > one.most ? TextStyle.Error : TextStyle.Muted))]) { wraps = true, key = "budget" };
   }

   private EntryPart entries_of(string of)
   {
      return new EntryPart(this, of.Replace('_', ' '), battle => Conditions.names(battle, of))
      {
         add = (battle, name) => Conditions.add(battle, of, name),
         copy = (battle, name, made) => Conditions.add(battle, of, made, name),
         rename = (battle, old, name) => Conditions.rename(battle, of, old, name),
         remove = (battle, name) => Conditions.remove(battle, of, name),
         move = (battle, name, by) => Conditions.move(battle, of, name, by),
         tip = (battle, name) => Conditions.line_of(of, Conditions.record(battle, of, name)),
      };
   }

   private Column form(BattleProject battle, string name)
   {
      JsonObject one = Conditions.record(battle, kind, name);
      return Fields.column(
         new Label(name, TextStyle.Heading), used_by(battle, name),
         new Button("Logic...", () => page.open_logic($"{kind}:{name}"))
         { tip = "Show its .ceffect logic on Logic > Effects" },
         fields.node(battle, kind, name, one),
         new Label("Texts", TextStyle.Heading),
         texts.node(Conditions.texts_of(battle, kind, name), new TextsActions
         {
            set = (slot, text, is_message) => edit("Condition text",
                                                   () => Conditions.set_text(project, kind, name, slot, text,
                                                                             is_message)),
            problem = text => Conditions.text_problem(project, kind, text),
            messages = StepEffects.message_choices(battle), is_fixed = ConditionKind.of(kind).slots is not null,
            offers = ConditionKind.of(kind).usual_slots,
         }),
         handlers[kind].node(battle, name));
   }

   private Label used_by(BattleProject battle, string name)
   {
      string text;

      try
      {
         text = "Named by: " + Fields.listed(Conditions.users(battle, kind, name), "nothing (no effect logic yet)");
      }
      catch (DocumentError error)
      {
         text = $"Named by: unknown while a source does not parse ({error.Message})";
      }

      List<string> scenarios = Conditions.bench_users(battle, kind, name);
      return Fields.note(scenarios.Count > 0 ? $"{text}\nBench scenarios: {string.Join(", ", scenarios)}" : text);
   }
}
