using System.Globalization;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Fields;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Projects;

/// <content>The pages of the fade, the warps and the checks after a step.</content>
public sealed partial class FieldFramePanel
{
   private const string RUNNER_FADE = "the runner's own (linear)";
   private const double HOOKS_HEIGHT = 140;

   private static readonly Dictionary<string, string> flag_texts = new()
   {
      ["alternate"] = "Alternate: the background and sprite palettes take turns, two calls a step",
      ["from_shown"] = "From the shown: a fade-out starts from the coefficient on screen (under a tint)",
      ["first_at_once"] = "First at once: the first call steps without waiting the delay",
   };
   private static readonly Dictionary<string, (string label, string own, string other)> door_texts = new()
   {
      ["door_enter"] = ("Enters a door", "toward the door's cell", "walks up into it"),
      ["exit_door"] = ("Leaves a door", "the door's exit direction", "walks down out of it"),
   };
   private static readonly Dictionary<string, string> step_texts = new()
   {
      ["spotter"] = "a spotter's approach takes the frame",
      ["on_frame"] = "an on-frame trigger takes it (its script starts at the event's turn)",
      ["on_step"] = "a finished step: the game's hook may name a script (hook)",
      ["check"] = "a game check when nothing took the frame: an encounter check (hook)",
      ["event"] = "the field's event: a warp, a script (with a hook: the game's)",
      ["expiry"] = "a timed field effect's expiry message",
      ["trigger"] = "an on-frame trigger when nothing took the frame and the field is free",
      ["frame_trigger"] = "an on-frame trigger whenever no script runs and no event waits",
   };
   private static readonly string[] step_choices =
      [.. FieldProfile.step_items, .. FieldProfile.step_hooks.Keys.Where(k => k != FieldProfileEdits.EVENT)];
   private static readonly Dictionary<string, string> script_texts = new()
   {
      ["start"] = "Before a script starts (hook)", ["end"] = "Once a script ended (hook)",
      ["stop"] = "Stops a running script (condition)", ["release"] = "As a script releases the field (hook)",
   };
   private static readonly Dictionary<string, string> cell_texts = new()
   {
      ["metatile"] = "A script's metatile (hook)", ["movement"] = "A script's movement type (hook)",
   };

   private int picked_step = -1;
   private string step_choice = step_choices[0];
   private string step_hook = "";

   // -- fade ------------------------------------------------------------------------------------------------------

   private Column fade_tab(JsonObject shown)
   {
      bool is_own = document is not null;
      JsonObject? fade = FieldProfileEdits.fade(shown);
      string? style = fade?.text(FieldProfileEdits.STYLE);
      IReadOnlyList<string> styles = FieldProfile.fade_styles;

      NumberField number(string label, string key, int lowest, int highest)
      {
         return new NumberField(label, fade?.get(key) is long given ? given : lowest, lowest, highest, n => edit(
            $"Fade {key}", data => FieldProfileEdits.set_fade_value(data, key, (long)n)))
         {
            key = key, enabled = is_own && style == FieldProfileEdits.fade_numbers[key],
         };
      }

      return new Column(
      [
         new Choice("Style", [RUNNER_FADE, .. styles], styles.position(style) + 1, i => edit(
            "Fade style", data => FieldProfileEdits.set_fade_style(data, i > 0 ? styles[i - 1] : null)))
         {
            enabled = is_own,
         },
         number("Frames (linear; 0: the engine's)", "frames", 0, FieldProfile.MAX_FRAMES),
         number("Step (stepped, of 16 levels)", "delta", 1, FieldProfile.FADE_FULL),
         number("Hold the last step (calls)", "hold", 0, FieldProfile.MAX_FRAMES),
         .. FieldProfileEdits.fade_flags.Select(key =>
                                                new Check(flag_texts[key], Rules.is_set(fade?.get(key)), on => edit(
            $"Fade {key}", data => FieldProfileEdits.set_fade_value(data, key, on)))
         {
            key = key, enabled = is_own && style == FieldProfileEdits.fade_numbers["delta"],
         }),
         new Label("The style the warps' fade and white transitions use, and the script fade op. A `fade` stage in " +
                   "the " +
                   "frame steps it; without one the warp steps it. Which warps fade white is the world's: its fade " +
                   "rules (the World page's Field tab)."),
      ]);
   }

   // -- warp ------------------------------------------------------------------------------------------------------

   private Column warp_tab(JsonObject shown)
   {
      JsonObject warp = FieldProfileEdits.warp(shown);
      JsonObject slow = warp.child(FieldProfileEdits.FADE_IN) ?? [];
      string slow_when = FieldProfileEdits.hook_name(slow.get(FieldProfile.WHEN));
      int slow_step = (int)slow.integer(FieldProfileEdits.FADE_IN_STEP, 1);
      int frames = (int)Math.Clamp(warp.integer(FieldProfileEdits.LOAD_FRAMES, 0), 0, FieldProfile.MAX_FRAMES);
      void set_slow(string when, int step) => edit(
         "Slow fade-in", data => FieldProfileEdits.set_fade_in(data, when.Trim(), step));
      return new Column(
         new Column(
            door_choice(warp, "door_enter"), door_choice(warp, "exit_door"),
               hook_list(warp, "leave", "As it covers (hooks)"),
            hook_list(warp, "covered_until", "Covered until (conditions)"),
            new NumberField("Covered frames (0: it loads the frame it is covered)", frames, 0, FieldProfile.MAX_FRAMES,
                            n => edit("Covered frames", data => FieldProfileEdits.set_load_frames(data, (int)n)))
            {
               key = "load frames",
            },
            new Label("On a covered frame"), frame_hooks(warp, frames),
            hook_field(warp, "arrive_with", "Loads with (hook)", "none: the runner loads the destination"),
            hook_list(warp, "arrive", "Once it shows (hooks)"),
            new Row(new TextField("Slow fade-in while (condition)", slow_when, text => set_slow(text, slow_step))
                    {
                       weight = 1, placeholder = "none: the fade-in's own speed",
                    },
                    new NumberField("step", slow_step, 1, FieldProfile.FADE_FULL, n => set_slow(slow_when, (int)n))),
            hook_field(warp, "exit_hook", "Game's exit (condition)", "none: the runner's fade-in"),
            new Check("The field runs (idle) in every phase, not only at the doors",
                      warp.get(FieldProfileEdits.FIELD_RUNS) is true,
                      on => edit("Warp field_runs", data => FieldProfileEdits.set_field_runs(data, on))),
            new TextField("A script's or a slot's warp starts (hook)", FieldProfileEdits.warp_starting(shown) ?? "",
                          text => edit("Warp starting hook",
                                       data => FieldProfileEdits.set_warp_starting(data, text.Trim())))
            {
               placeholder = "none: the runner's own warp",
            })
         {
            enabled = document is not null,
         },
         new Label("Hooks are functions of the game's (a link error if it does not define them); a condition answers " +
                   "true or false. Empty fields keep the runner's own warp."));
   }

   private Choice door_choice(JsonObject warp, string key)
   {
      (string own, string other) = FieldProfile.warp_choices[key];
      (string label, string own_text, string other_text) = door_texts[key];
      return new Choice(label, [$"{own}: {own_text}", $"{other}: {other_text}"], warp.text(key) == other ? 1 : 0,
                        i => edit(
         $"Warp {key}", data => FieldProfileEdits.set_warp_choice(data, key, i == 0 ? own : other)));
   }

   private TextField hook_list(JsonObject warp, string key, string label)
   {
      IEnumerable<string> names = warp.array(key)?.Select(FieldProfileEdits.hook_name) ?? [];
      return new TextField(label, string.Join(", ", names), text => edit(
         $"Warp {key}", data => FieldProfileEdits.set_warp_hooks(
            data, key, text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries))))
      {
         placeholder = "none (names, separated by commas)",
      };
   }

   private TextField hook_field(JsonObject warp, string key, string label, string placeholder)
   {
      return new TextField(label, FieldProfileEdits.hook_name(warp.get(key)), text => edit(
         $"Warp {key}", data => FieldProfileEdits.set_warp_hook(data, key, text.Trim())))
      {
         placeholder = placeholder,
      };
   }

   private Table frame_hooks(JsonObject warp, int frames)
   {
      JsonObject hooks = warp.child(FieldProfileEdits.ON_LOAD_FRAME) ?? [];
      List<IReadOnlyList<TableCell>> rows = Enumerable.Range(1, frames).Select(IReadOnlyList<TableCell> (frame) =>
         [$"{frame}", FieldProfileEdits.hook_name(hooks.get(frame.ToString(CultureInfo.InvariantCulture)))]).ToList();
      return new Table([new TableColumn("Frame"), new TableColumn("Hook (empty: none)", CellKind.Text)], rows)
      {
         key = "frame hooks", height = HOOKS_HEIGHT,
         commit = (row, _, text) => edit("Covered frame hook", data => FieldProfileEdits.set_load_frame_hook(
            data, row + 1, text.Trim())),
      };
   }

   // -- steps -----------------------------------------------------------------------------------------------------

   private Column steps_tab(JsonObject shown)
   {
      bool is_own = document is not null;
      List<StepCheck> order = FieldProfileEdits.step_order(shown);
      picked_step = picked_step < order.Count ? picked_step : -1;
      return new Column(
      [
         new EntryList(order.Select((step, i) => new ListEntry(
            $"{i}", string.IsNullOrEmpty(step.hook) ? step.item : $"{step.item}: {step.hook}")
         {
            tip = step_texts.GetValueOrDefault(step.item, step.item),
         }).ToList(), picked_step >= 0 ? $"{picked_step}" : null, id =>
         {
            picked_step = int.Parse(id, CultureInfo.InvariantCulture);
            refresh();
         })
         {
            key = "steps", weight = 1,
         },
         new Row(new Choice(null, step_choices.Select(s => $"{s}: {step_texts[s]}").ToList(),
                            step_choices.position(step_choice),
                            i =>
                            {
                               step_choice = step_choices[i];
                               refresh();
                            }) { key = "step", weight = 1 },
                 new TextField(null, step_hook, text => step_hook = text)
                 {
                    key = "step hook", placeholder = "hook name (on_step, check; an event's own)", live = true,
                 },
                 new Button("Add", add_step) { tip = "Add it at the end (an event replaces the event)" },
                 new Button("Remove", () => edit_step("Remove step item", FieldProfileEdits.remove_step)),
                 new Button("Up", () => move_step(-1)) { tip = "Earlier: checked first" },
                 new Button("Down", () => move_step(1)))
         {
            enabled = is_own,
         },
         new Row(new Label("No step on:"),
                 FormParts.checks("no step on", FieldProfileEdits.moves, FieldProfileEdits.no_step_on(shown),
                                  kinds => edit("No step on", data => FieldProfileEdits.set_no_step_on(data, kinds))))
         {
            enabled = is_own,
         },
         .. FieldProfileEdits.script_hooks.Select(key => new TextField(
            script_texts[key], FieldProfileEdits.script_hook(shown, key) ?? "",
            text => edit($"Script {key} hook", data => FieldProfileEdits.set_script_hook(data, key, text.Trim())))
         {
            placeholder = "none", enabled = is_own,
         }),
         .. FieldProfile.cell_hooks.Select(key => new TextField(
            cell_texts[key], FieldProfileEdits.cell_hook(shown, key) ?? "",
            text => edit($"Map edit {key} hook", data => FieldProfileEdits.set_cell_hook(data, key, text.Trim())))
         {
            placeholder = "none: the engine's own ids", enabled = is_own,
         }),
         new Check("A spotter's script ended: its group stops spotting until it spawns again",
                   FieldProfileEdits.spotters_stop(shown),
                   on => edit("Spotters stop", data => FieldProfileEdits.set_spotters_stop(data, on)))
         {
            enabled = is_own,
         },
         new Label("After the field moved the runner makes these checks in order; the first that takes the frame " +
                   "wins, " +
                   "and the field's event is handled where \"event\" stands. While the controls are locked only the " +
                   "event and frame_trigger run."),
      ]);
   }

   private void add_step()
   {
      bool has_hook = step_hook.Trim().Length > 0 && FieldProfile.step_hooks.ContainsKey(step_choice);
      edit("Add step item", data => picked_step = FieldProfileEdits.add_step(
         data, step_choice, has_hook ? step_hook.Trim() : null));
   }

   private void move_step(int by)
   {
      edit_step("Move step item", (data, row) => picked_step = FieldProfileEdits.move_step(data, row, by));
   }

   private void edit_step(string label, Action<JsonObject, int> change)
   {
      if (picked_step < 0)
      {
         say($"{label}: select one first");
      }
      else
      {
         edit(label, data => change(data, picked_step));
      }
   }
}
