using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Movement modes tab: on foot, and what the player rides.</summary>
/// <param name="page">The page it is on.</param>
public sealed class ModesPanel(WorldPage page) : WorldPanel(page)
{
   private const double LIST_WIDTH = 300;
   private string? picked;

   /// <inheritdoc/>
   public override string id => "movement_modes";

   /// <inheritdoc/>
   public override string title => "Movement modes";

   /// <inheritdoc/>
   public override Document? undo_document => world?.file;

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      List<ModeRow> rows = MovementModes.rows(open.file.data);
      ModeRow? row = rows.Find(r => r.name == picked) ?? rows.FirstOrDefault();
      picked = row?.name;
      return new Split(
         true,
         new Column(new Label("Class 0 is on foot; scripts switch with `vehicle NAME;`."),
                    FormParts.list("modes", rows.Select(r => new ListEntry(r.name, $"{r.index} {r.name}")), picked,
                                   name =>
                                   {
                                      picked = name;
                                      refresh();
                                   }),
                    new Row(new Button("Add...", () => attempt(add)), new Button("Rename...", () => attempt(rename)),
                            new Button("Remove", () => attempt(remove))),
                    new Row(new Button("Up", () => move(-1)) { tip = "Lower class number (class 0 stays on foot)" },
                            new Button("Down", () => move(1)) { tip = "Higher class number" }))
         {
            width = LIST_WIDTH,
         },
         new Column(row is null ? null : new Scroll(form(open, row)) { weight = 1 },
                    FormParts.problem(ElevationLevels.problem(open.file.data)))
         {
            weight = 1,
         });
   }

   private Column form(World open, ModeRow row)
   {
      List<string> behaviors = open.file.data.array("behaviors")?.objects()
                                   .Select(b => Rules.text_of(b.get("name"))).ToList() ?? [];
      return new Column(
         speed("Walk speed (pixels per frame)", "walk", row.walk),
            speed("Run speed (pixels per frame)", "run", row.run),
         new Check("may run", row.can_run is not false, on => set("can_run", on ? null : false)),
         new Check("steps back onto land on foot (dismount)", row.dismount, on => set("dismount", on ? true : null))
         {
            enabled = row.index != 0,
         },
         number("Turn in place (frames)", "turn_frames", row.turn_frames, WorldSettings.MAX_TURN_FRAMES) with
         {
            tip = "Frames a turn in place takes in this mode (default: the field's own)",
         },
         new Check("bumps into what blocks it (walks in place)", row.bumps, on => set("bumps", on ? true : null)),
         new Check("keeps moving into another held direction (no turn first)", row.keeps_moving,
                   on => set("keeps_moving", on ? true : null)),
         number("First animation", "first_animation", row.first_animation, WorldSettings.MAX_FIRST_ANIMATION) with
         {
            step = WorldSettings.ANIMATION_SET,
         },
         new Check("Passable: every behavior that lets it in", row.passable is null,
                   on => set("passable", on ? null : new JsonArray())),
         FormParts.checks("passable", behaviors, row.passable?.ToList() ?? [],
                          names => set("passable", new JsonArray(names))) with
         {
            enabled = row.passable is not null,
         },
         new Label($"Enters: {(row.enters.Count > 0 ? string.Join(", ", row.enters) : "nothing")}") { key = "enters" });
   }

   private Choice speed(string label, string key, object? value)
   {
      return Choice.of(label, WorldSettings.SPEEDS.Select(s => $"{s}").ToList(), Rules.text_of(value),
                       text => set(key, long.Parse(text)));
   }

   /// <summary>A number that 0 leaves to the default.</summary>
   private NumberField number(string label, string key, object? value, int highest)
   {
      return new NumberField(label, value is long given and not 0 ? given : null, 0, highest,
                             n => set(key, n == 0 ? null : (long)n))
      {
         placeholder = "default", clear = () => set(key, null),
      };
   }

   private void set(string key, object? value)
   {
      if (picked is string name)
      {
         edit_world("Mode", data => MovementModes.set(data, name, key, value));
      }
   }

   private async Task add()
   {
      if (await ask_name("Add movement mode") is string name &&
          edit_world("Add mode", data => MovementModes.add(data, name)))
      {
         picked = name;
         refresh();
      }
   }

   private async Task rename()
   {
      if (picked is not string old)
      {
         explain("Rename movement mode", "movement mode");
      }
      else if (await host.ask_text("Rename movement mode", "New name:", old) is string name && await may_change(old) &&
               edit_world("Rename mode", data => MovementModes.rename(data, old, name)))
      {
         picked = name.Trim();
         refresh();
      }
   }

   private async Task remove()
   {
      if (picked is not string name)
      {
         explain("Remove movement mode", "movement mode");
      }
      else if (await may_change(name))
      {
         edit_world("Remove mode", data => MovementModes.remove(data, name));
      }
   }

   private void move(int by)
   {
      if (picked is string name)
      {
         edit_world("Move mode", data => MovementModes.move(data, name, by));
      }
      else
      {
         explain("Move movement mode", "movement mode");
      }
   }

   /// <summary>Asks before a mode that scripts name changes.</summary>
   private async Task<bool> may_change(string name)
   {
      List<string> users = MovementModes.users(world!.file.path, name);
      return users.Count == 0 || await host.confirm(
         "Movement mode", $"The game's scripts name {JsonText.repr(name)}:\n{string.Join('\n', users)}\n\n" +
                          "They are not rewritten. Go ahead?", "Go ahead");
   }
}
