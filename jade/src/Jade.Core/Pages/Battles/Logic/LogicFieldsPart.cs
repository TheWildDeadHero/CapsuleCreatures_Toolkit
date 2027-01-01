using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The fields of a statement, with the values an expression can have and reads and calls to insert.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class LogicFieldsPart(EffectsPanel panel)
{
   private const double RANGE_WIDTH = 160;
   private static readonly StatementField when = new("when", FieldKind.Expression, true);

   private readonly Dictionary<string, string> typed = [];
   private readonly LogicReadPart reads = new(panel);
   private string? into;

   /// <summary>Forgets what was typed and not taken.</summary>
   public void forget()
   {
      typed.Clear();
      into = null;
   }

   /// <summary>The fields of the picked node.</summary>
   public Node node(BattleProject battle, JsonObject? now)
   {
      if (now is null || panel.picked is not NodePath path)
      {
         return new Group(path_title(), new Column());
      }

      bool is_handler = path.count == 2;
      IReadOnlyList<StatementField> fields = !is_handler ? StatementFields.of(now)
         : now.ContainsKey("stmt") ? [] : [when];
      List<string> values = fields.Where(is_value).Select(one => one.name).ToList();
      into = into is not null && values.Contains(into) ? into : values.FirstOrDefault();
      List<string> words = values.Count > 0 ? LogicCatalog.words(battle) : [];
      OrderedDictionary<string, List<string>> names = LogicNames.lists(battle);
      string title = is_handler ? "Handler: " + EffectFormatter.handler_head(now) : $"Statement: {now.text("stmt")}";
      return Fields.column(
         new Group(title, new Column([.. fields.Select(one => field_node(battle, now, path, one, names, words))]))
         {
            key = "selected",
         },
         into is null || !panel.is_editable ? null : reads.node(names, target(values), (text, replaces) =>
            insert(now, path, fields.First(one => one.name == into), text, replaces)));
   }

   private string path_title() => panel.picked is null ? "Selected: nothing" : "Block";

   private static bool is_value(StatementField field) => field.kind is FieldKind.Expression or FieldKind.Expressions;

   private Choice? target(List<string> values)
   {
      return values.Count < 2 ? null : Choice.of("Into", values, into, name =>
      {
         into = name;
         panel.refresh();
      });
   }

   private Node field_node(BattleProject battle, JsonObject now, NodePath path, StatementField field,
                           OrderedDictionary<string, List<string>> names, List<string> words)
   {
      string text = StatementFields.text_of(now, field);
      Node made = field.kind switch
      {
         FieldKind.Flag => new Check(field.name, text.Length > 0, given => set(path, field, given ? "1" : "")),
         FieldKind.Expression or FieldKind.Expressions => value_node(battle, path, field, text, words),
         FieldKind.Choice => Fields.choice(field.name, field.choices!, text, given => set(path, field, given)),
         FieldKind.Id when field.is_optional => Fields.optional_choice(
            field.name, names.GetValueOrDefault(field.list) ?? [], text.Length > 0 ? text : null,
            given => set(path, field, given ?? "")),
         FieldKind.Id => Fields.choice(field.name, names.GetValueOrDefault(field.list) ?? [], text,
                                       given => set(path, field, given)),
         _ => new TextField(field.name, text, given => set(path, field, given))
         {
            suggestions = field.kind is FieldKind.Subject or FieldKind.Side ? LogicCatalog.battlers() : [],
         },
      };
      return made with { enabled = panel.is_editable, key = $"field {field.name}" };
   }

   private Row value_node(BattleProject battle, NodePath path, StatementField field, string text, List<string> words)
   {
      string shown = typed.GetValueOrDefault(field.name, text);
      string? problem = shown == text ? null : problem_of(field, shown);
      Bounds? range = field.kind == FieldKind.Expression && shown.Trim().Length > 0 && problem is null
         ? LogicCheck.range(battle, panel.tree!, path.then(field.name), shown) : null;
      return new Row(
         Fields.expression(field.name, shown, given => set_value(path, field, given), words, problem) with
         {
            weight = 1, key = $"value {field.name}",
         },
         new Label(range is Bounds known ? $"range {known.low}..{known.high}" : "range: ?", TextStyle.Muted)
         {
            width = RANGE_WIDTH,
         });
   }

   private static string? problem_of(StatementField field, string text)
   {
      try
      {
         foreach (string one in field.kind == FieldKind.Expressions ? text.Split(',') : [text])
         {
            LogicParts.expression(one);
         }

         return null;
      }
      catch (DocumentError error)
      {
         return error.Message;
      }
   }

   private bool set(NodePath path, StatementField field, string text)
   {
      return panel.change($"Edit {field.name}", tree =>
      {
         StatementFields.set(tree, path, field, text);
         return null;
      });
   }

   private void set_value(NodePath path, StatementField field, string text)
   {
      if (set(path, field, text))
      {
         typed.Remove(field.name);
      }
      else
      {
         typed[field.name] = text;
         panel.refresh();
      }
   }

   private void insert(JsonObject now, NodePath path, StatementField field, string text, bool replaces)
   {
      string before = replaces ? "" : typed.GetValueOrDefault(field.name, StatementFields.text_of(now, field)).Trim();
      set_value(path, field, before.Length > 0 ? $"{before} {text}" : text);
   }
}
