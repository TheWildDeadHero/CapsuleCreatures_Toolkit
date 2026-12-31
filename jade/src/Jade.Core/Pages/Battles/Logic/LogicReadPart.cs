using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>Builds what an expression can read and the functions it can call.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class LogicReadPart(EffectsPanel panel)
{
   private const string GLOBAL = "(global)";
   private const string COUNT_TIP =
      "Arguments: odds(n, m) runs user on target; a third names the battler it is by, a fourth the battler it is on";

   private int subject;
   private int field;
   private string argument = "";
   private int function;
   private int count;

   /// <summary>The fields to build a read and a call.</summary>
   /// <param name="names">The battle's names.</param>
   /// <param name="target">The choice of the expression they go into, or null.</param>
   /// <param name="insert">Takes the text, and whether it replaces what the expression is.</param>
   public Node node(OrderedDictionary<string, List<string>> names, Choice? target, Action<string, bool> insert)
   {
      return Fields.column(target, read_node(names, insert), call_node(insert));
   }

   private Group read_node(OrderedDictionary<string, List<string>> names, Action<string, bool> insert)
   {
      (string who, OrderedDictionary<string, RefSpec> has) = LogicCatalog.SUBJECTS[subject];
      field = Math.Min(field, has.Count - 1);
      (string name, RefSpec spec) = has.GetAt(field);
      List<string> choices = LogicCatalog.arguments(names, spec.argument);
      argument = spec.argument is null ? "" : choices.Contains(argument) ? argument : choices.FirstOrDefault() ?? "";
      string head = who == GLOBAL ? name : $"{who}.{name}";
      string text = spec.argument is null ? head
         : $"{head}({(argument.Length > 0 ? EffectFormatter.format_id(argument) : "")})";
      return new Group("Values: read a subject's field", Fields.row(
         new Choice(null, LogicCatalog.SUBJECTS.Select(one => one.subject).ToList(), subject,
                    at => set(() => subject = at))
         {
            key = "subject",
         },
         new Choice(null, has.Select(one => $"{one.Key}  ({one.Value.kind})").ToList(), field,
                    at => set(() => field = at))
         {
            key = "field",
         },
         spec.argument is null ? null
            : Choice.of(null, choices, argument, one => set(() => argument = one)) with { key = "argument" },
         new Label(text, TextStyle.Mono) { key = "read", selectable = true },
         new Button("Insert read", () => insert(text, false)) { tip = "Add this read to the expression" },
         new Button("Replace by read", () => insert(text, true)) { tip = "Make this read the expression" }));
   }

   private Group call_node(Action<string, bool> insert)
   {
      FunctionChoice now = LogicCatalog.FUNCTIONS[function];
      count = Math.Clamp(count, now.least, now.most);
      string text = LogicCatalog.call(now.name, count);
      return new Group("Values: call a function", Fields.column(
         Fields.row(
            new Choice(null, LogicCatalog.FUNCTIONS.Select(one => one.signature).ToList(), function,
                       at => set(() => function = at)) { key = "function" },
            new NumberField("Arguments", count, now.least, now.most, to => set(() => count = (int)to))
            {
               enabled = now.most > now.least, tip = COUNT_TIP,
            },
            new Label(text, TextStyle.Mono) { key = "call", selectable = true },
            new Button("Insert call", () => insert(text, false)) { tip = "Add this call to the expression" },
            new Button("Replace by call", () => insert(text, true)) { tip = "Make this call the expression" }),
         Fields.note($"{now.signature}: {now.text}")));
   }

   private void set(Action change)
   {
      change();
      panel.refresh();
   }
}
