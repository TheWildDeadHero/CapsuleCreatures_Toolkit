using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Behaviors tab: what the cells of each behavior do.</summary>
/// <param name="page">The page it is on.</param>
public sealed class BehaviorsPanel(WorldPage page) : WorldPanel(page)
{
   private const double LIST_WIDTH = 280;
   private string? picked;

   /// <inheritdoc/>
   public override string id => "behaviors";

   /// <inheritdoc/>
   public override string title => "Behaviors";

   /// <inheritdoc/>
   public override Document? undo_document => world?.file;

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      List<BehaviorRow> rows = Behaviors.rows(open.file.data);
      BehaviorRow? row = rows.Find(r => r.name == picked) ?? rows.FirstOrDefault();
      return new Split(
         true,
         new Column(new Label("Behaviors (index: the cells' behavior)"),
                    FormParts.list("behaviors", rows.Select(r => new ListEntry(r.name, $"{r.index} {r.name}")),
                                   row?.name,
                                   name =>
                                   {
                                      picked = name;
                                      refresh();
                                   }),
                    new Button("Add...", () => attempt(add)) { tip = "A new behavior, entered by every mode" })
         {
            width = LIST_WIDTH,
         },
         new Column(row is null ? null : new Scroll(form(open, row)) { weight = 1 },
                    new Label("Maps name behaviors in their behavior dictionaries; World > Validate compiles the " +
                              "world " +
                              "as the build does.", TextStyle.Muted)) { weight = 1 });
   }

   private Column form(World open, BehaviorRow row)
   {
      List<string> modes = MovementModes.names(open.file.data);
      return new Column(
         new Check("solid (nothing enters)", row.solid,
                   on => edit_world("Behavior", data => Behaviors.set_solid(data, row.name, on))),
         Choice.of("Does", WorldSettings.BEHAVIOR_KINDS, row.kind, kind => set_kind(row, kind, row.direction)) with
         {
            tip = "slide: keeps the walker going until blocked; ledge: jumped over moving its direction (whatever " +
                  "the " +
                  "cell's own collision), a wall otherwise; push: a forced step; counter: A facing it talks to the " +
                  "object beyond",
         },
         Choice.of("Direction", Rules.DIRECTIONS, row.direction ?? Rules.DIRECTIONS[0],
                   direction => set_kind(row, row.kind, direction)) with
         {
            enabled = Behaviors.has_direction(row.kind),
         },
         new Label("Walls"),
         FormParts.checks("walls", Rules.DIRECTIONS, row.walls.ToList(),
                          sides => edit_world("Behavior walls",
                                              data => Behaviors.set_walls(data, row.name, sides))) with
         {
            tip = "A step leaving the cell on a side, or entering it from there, is blocked",
         },
         new Check("Entered by every movement mode", row.passable is null, on => set_passable(row, on ? null : [])),
         FormParts.checks("passable", modes, row.passable?.ToList() ?? modes, names => set_passable(row, names)) with
         {
            enabled = row.passable is not null,
         });
   }

   private void set_kind(BehaviorRow row, string kind, string? direction)
   {
      edit_world("Behavior", data => Behaviors.set_kind(data, row.name, kind, direction ?? Rules.DIRECTIONS[0]));
   }

   private void set_passable(BehaviorRow row, IReadOnlyList<string>? modes)
   {
      edit_world("Behavior", data => Behaviors.set_passable(data, row.name, modes));
   }

   private async Task add()
   {
      if (await ask_name("Add behavior") is string name &&
          edit_world("Add behavior", data => Behaviors.add(data, name)))
      {
         picked = name;
      }
   }
}
