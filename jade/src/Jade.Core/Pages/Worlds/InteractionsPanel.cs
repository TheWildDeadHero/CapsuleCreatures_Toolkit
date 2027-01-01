using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Interactions tab: scripts that run when the player looks at a cell of a behavior.</summary>
/// <param name="page">The page it is on.</param>
public sealed class InteractionsPanel(WorldPage page) : WorldPanel(page)
{
   private const string ANY = "(any)";
   private const string NO_FLAG = "(none)";
   private const double TABLE_WEIGHT = 3;
   private const double FORM_WEIGHT = 2;

   private static readonly TableColumn[] columns =
   [
      new("#"), new("Behavior"), new("Facing"), new("Mode"), new("Flag"), new("Same level"), new("After actions"),
         new("Script"),
   ];

   private int picked = -1;
   private JsonObject form = [];

   /// <inheritdoc/>
   public override string id => "interactions";

   /// <inheritdoc/>
   public override string title => "Interactions";

   /// <inheritdoc/>
   public override Document? undo_document => world?.file;

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      List<JsonObject> rules = Interactions.rules(open.file.data);
      picked = picked < rules.Count ? picked : -1;
      List<string> problems = Interactions.problems(open);
      bool is_wrong = problems.Any(p => p.StartsWith("error", StringComparison.Ordinal));
      return new Column(
         new Label("Facing a cell when no object or sign answers: the first rule that holds runs its script. Rules " +
                   "are " +
                   "tried top to bottom."),
         new Split(true, new Column(
                      new Table(columns, rules.Select((rule, i) => cells(i, rule)).ToList())
                      {
                         key = "rules", weight = 1, selected_row = picked, select = (row, _) => pick(rules, row),
                      },
                      new Row(new Button("Up", () => move(-1)) { tip = "Try the chosen rule earlier" },
                              new Button("Down", () => move(1)) { tip = "Try the chosen rule later" },
                              new Button("Remove", remove)))
                   {
                      weight = TABLE_WEIGHT,
                   }, new Scroll(rule_form(open)) { weight = FORM_WEIGHT })
         {
            weight = 1,
         },
         problems.Count == 0
            ? new Label($"{rules.Count} rule(s); the map compiler takes them.") { key = "problem" }
            : FormParts.problem(string.Join('\n', problems), is_wrong ? TextStyle.Error : TextStyle.Warning));
   }

   private static IReadOnlyList<TableCell> cells(int index, JsonObject rule)
   {
      string text(string key, string none) => rule.get(key) is object value ? Rules.text_of(value) : none;
      string yes(string key) => Rules.is_set(rule.get(key)) ? "yes" : "";
      return
      [
         $"{index}", text("behavior", ""), text("facing", ANY), text("vehicle", ANY), text("flag", NO_FLAG),
            yes("same_level"),
         yes("after_actions"), text("script", ""),
      ];
   }

   private Column rule_form(World open)
   {
      List<string> behaviors = Interactions.behavior_names(open.file.data);
      ScriptNames? names = open.names().value;

      if (!behaviors.Contains(form.text("behavior") ?? ""))
      {
         form["behavior"] = behaviors.FirstOrDefault() ?? "";
      }

      return new Column(
         Choice.of("Behavior", behaviors, form.text("behavior"), name => set("behavior", name)) with
         {
            tip = "The behavior of the cell the player faces (the World page's Behaviors)",
         },
         FormParts.named("Script", form.text("script"), names?.scripts ?? [], name => set("script", name)) with
         {
            tip = "A script of the world's scripts manifest",
         },
         choice("Facing", "facing", ANY, Rules.DIRECTIONS),
         choice("Movement mode", "vehicle", ANY, MovementModes.names(open.file.data)),
         FormParts.named("Flag set", form.text("flag"), names?.flags ?? [],
                         name => set("flag", name.Length > 0 && name != NO_FLAG ? name : null)) with
         {
            placeholder = NO_FLAG, tip = "A flag of the world's scripts manifest that must be set, or none",
         },
         new Check("the faced cell is on the player's level", form.get("same_level") is true,
                   on => set("same_level", on)),
         new Check("only after the field actions had nothing to do", form.get("after_actions") is true,
                   on => set("after_actions", on)),
         new Row(new Button("Add", add) { tip = "Add the form's rule after the chosen one (or last)" },
                 new Button("Apply", apply) { tip = "Change the chosen rule to the form's" }));
   }

   private Choice choice(string label, string key, string none, IReadOnlyList<string> names)
   {
      return Choice.of(label, [none, .. names], form.text(key) ?? none, name => set(key, name == none ? null : name));
   }

   private void set(string key, object? value)
   {
      form[key] = value;
      refresh();
   }

   private void pick(List<JsonObject> rules, int row)
   {
      picked = row;

      if (row >= 0 && row < rules.Count)
      {
         form = JsonValues.copy_object(rules[row]);
      }

      refresh();
   }

   private JsonObject given()
   {
      JsonObject rule = [];

      foreach (string key in Interactions.keys)
      {
         rule[key] = form.get(key);
      }

      return rule;
   }

   private void add()
   {
      int at = -1;

      if (edit_world("Add interaction",
                     data => at = Interactions.add(data, given(), picked >= 0 ? picked + 1 : null)))
      {
         picked = at;
         refresh();
      }
   }

   private void apply()
   {
      if (is_chosen("Apply interaction"))
      {
         edit_world("Interaction", data => Interactions.set(data, picked, given()));
      }
   }

   private void remove()
   {
      if (is_chosen("Remove interaction"))
      {
         edit_world("Remove interaction", data => Interactions.remove(data, picked));
      }
   }

   private void move(int by)
   {
      if (is_chosen("Move interaction"))
      {
         edit_world("Move interaction", data => picked = Interactions.move(data, picked, by));
      }
   }

   private bool is_chosen(string action)
   {
      if (picked < 0)
      {
         explain(action, "interaction rule");
      }

      return picked >= 0;
   }
}
