using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Methods that make one creature out of others.</summary>
internal sealed class CombinationPanel : BattlePanel
{
   private const string NOTE =
      "A combination method makes one creature out of others, items from the bag, or both: a script runs it " +
      "(`combine " +
      "open NAME`), the player picks the inputs, each slot's requirement must hold, then the first result rule that " +
      "matches names the result (none: refused; or one is picked among all that match). Its level, its moves and " +
      "what the inputs leave it (the `on combine` logic: inherit ...) follow; consumed inputs go once it is placed.";

   private const string METHOD = "method";
   private const string SLOTS = "slots";
   private const string TABLES = "tables";
   private const string RULES = "rules";
   private const string MOVES = "moves";
   private const string MESSAGES = "messages";
   private const string SET_MESSAGE = "Combination message";

   private static readonly List<Tab> tabs =
   [
      new(METHOD, "Method"), new(SLOTS, "Slots"), new(TABLES, "Tables"), new(RULES, "Rules"), new(MOVES, "Moves"),
      new(MESSAGES, "Messages"),
   ];

   private readonly EntryPart methods;
   private readonly CombineMethodPart method;
   private readonly CombineTablePart tables;
   private readonly CombineRulePart rules;
   private readonly CombinePassPart passed;
   private readonly CombinePreviewPart preview;
   private string tab = METHOD;

   /// <summary>Makes the panel.</summary>
   public CombinationPanel(BattlePage page) : base(page)
   {
      method = new CombineMethodPart(this);
      tables = new CombineTablePart(this);
      rules = new CombineRulePart(this);
      passed = new CombinePassPart(this);
      preview = new CombinePreviewPart(this);
      methods = new EntryPart(this, "combination method", Combination.LIST.names)
      {
         add = (battle, name) => Combination.add(battle, name), remove = Combination.remove,
         rename = (battle, old, name) => Combination.rename(battle, old, name),
         move = (battle, name, by) => Combination.LIST.move(battle, name, by),
      };
   }

   /// <inheritdoc/>
   public override string id => "combination";

   /// <inheritdoc/>
   public override string title => "Combination";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(Fields.note(NOTE), methods.beside(battle, name => form(battle, name)));
   }

   private Column form(BattleProject battle, string name)
   {
      JsonObject one = Combination.LIST.entry(battle, name);
      MethodRow row = Combination.rows(battle).First(given => given.name == name);
      List<string> named = [.. row.users, .. Combination.script_users(battle, name)];
      return Fields.column(
         new Label(name, TextStyle.Heading),
         new Tabs(tabs, tab, picked =>
         {
            tab = picked;
            refresh();
         }, tab switch
         {
            METHOD => method.form(battle, name, one, row),
            SLOTS => method.slots(battle, name, one),
            TABLES => tables.node(battle, name, one),
            RULES => rules.node(battle, name, one),
            MOVES => passed.node(battle, name, one),
            _ => messages(battle, name, one),
         }) { key = "combination tabs" },
         Fields.note($"Named by: {Fields.listed(named, "no effect logic or script")}"),
         preview.node(battle, name, one));
   }

   private Column messages(BattleProject battle, string name, JsonObject one)
   {
      List<string> choices = StepEffects.message_choices(battle);
      return Fields.column(CombineCompiler.MOMENTS.Select(moment => Fields.optional_choice(
         moment, choices, one.child(MESSAGES)?.text(moment),
         key => edit(SET_MESSAGE, () => Combination.set_message(project, name, moment, key)))));
   }
}
