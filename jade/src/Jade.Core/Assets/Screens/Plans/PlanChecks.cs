using Jade.Core.Assets.Boxes;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>Checks a screen plan as the engine would run it.</summary>
public sealed class PlanChecks
{
   private readonly ScreenPlan plan;
   private readonly List<PlanProblem> found = [];

   private PlanChecks(ScreenPlan plan)
   {
      this.plan = plan;
   }

   /// <summary>What is wrong with a plan, errors first.</summary>
   /// <param name="plan">The plan.</param>
   /// <param name="manifest">Its assets, or null to check the plan alone.</param>
   /// <param name="is_later">Whether the layers the screen applies later count.</param>
   public static List<PlanProblem> check(ScreenPlan plan, Document? manifest, bool is_later = false)
   {
      PlanChecks checks = new(plan);
      checks.check_plan(manifest);

      if (manifest is not null && plan.given_mode is not null)
      {
         PlanAssets assets = new(manifest);
         PlanMemory memory = new(plan, assets, is_later);
         checks.found.AddRange(new PlanAssetChecks(plan, assets, memory).check());
      }

      return checks.found.OrderBy(p => !p.is_error).ToList();
   }

   private void error(string where, string message) => found.Add(new PlanProblem(true, where, message));

   private void warn(string where, string message) => found.Add(new PlanProblem(false, where, message));

   private void check_plan(Document? manifest)
   {
      if (!PlanFields.is_name(plan.data.get("name")))
      {
         error("plan", $"name {JsonText.repr(plan.data.get("name"))} is not snake_case");
      }

      if (plan.given_mode is null)
      {
         error("plan", $"mode {JsonText.repr(plan.data.get("mode"))}: 0-{ScreenPlan.MODES - 1}");
         return;
      }

      check_fields();
      check_names(PlanFields.WINDOWS, plan.windows.Select(w => w.name));
      check_names(PlanFields.SPRITES, plan.sprites.Select(s => s.name));
      check_layers();
      check_steps();
      check_fades();
      check_exit(manifest);

      for (int i = 0; i < plan.windows.Count; i++)
      {
         if (plan.windows[i].storage.tiles is var tiles and (< 1 or > BoxLimits.MAX_TILES))
         {
            error($"windows {i}", $"it covers {tiles} cells; a window has at most {BoxLimits.MAX_TILES} tiles " +
                                  "(window::kMaxTiles)");
         }
      }
   }

   private void check_fields()
   {
      foreach (string section in PlanFields.SECTIONS)
      {
         foreach ((int i, JsonObject item) in plan.items(section).Index())
         {
            foreach ((string key, object? value) in item)
            {
               attempt($"{section} {i}", () => PlanFields.check(section, key, value));
            }
         }
      }
   }

   private void check_names(string section, IEnumerable<string> names)
   {
      Dictionary<string, int> seen = [];

      foreach ((int i, string name) in names.Index())
      {
         if (!seen.TryAdd(name, i))
         {
            error($"{section} {i}",
                  $"the name {JsonText.repr(name)} is {section} {seen[name]}'s too (the export names a " +
                                    "constant after it)");
         }
      }
   }

   private void check_layers()
   {
      Dictionary<int, int> seen = [];
      IReadOnlyList<int> shown = ScreenPlan.layers_of(plan.mode);

      foreach ((int i, PlanLayer layer) in plan.layers.Index())
      {
         string where = $"layers {i}";

         if (!layer.is_later)
         {
            if (seen.TryGetValue(layer.bg, out int other))
            {
               error(where, $"BG{layer.bg} is in the plan twice (layers {other} and {i})");
            }

            seen[layer.bg] = i;
         }

         if (!shown.Contains(layer.bg))
         {
            error(where, $"mode {plan.mode} has no BG{layer.bg} (it shows BG{string.Join(", BG", shown)})");
         }

         if (layer.is_affine && !layer.is_set_to_8bpp)
         {
            warn(where, $"BG{layer.bg} is affine in mode {plan.mode}: its tiles are 8bpp (bpp8 on)");
         }
      }
   }

   private void check_steps()
   {
      if (plan.steps is not IReadOnlyList<string> steps)
      {
         error("steps", "steps is a list of words");
      }
      else if (steps.Count > PlanWords.max_steps || steps.Except(PlanWords.steps.Keys).Any())
      {
         error("steps", $"steps are at most {PlanWords.max_steps} of {string.Join(", ", PlanWords.steps.Keys)}");
      }
   }

   private void check_fades()
   {
      foreach (string which in ScreenPlan.TRANSITIONS)
      {
         attempt($"transition {which}", () => PlanFade.of(plan.transition(which)));
      }
   }

   private void check_exit(Document? manifest)
   {
      const string WHERE = "exit";

      if (plan.data.ContainsKey(WHERE) && !attempt(WHERE, () => PlanExit.check(plan.data[WHERE])))
      {
         return;
      }

      PlanExit exit = plan.exit;
      int calls = 0;

      try
      {
         calls = plan.out_calls;
      }
      catch (DocumentError)
      {
         // The transition's own problem says it.
      }

      if (exit.is_unfaded && calls > 0)
      {
         warn(WHERE, $"{exit.call}() never plays the out fade ({calls} calls): the screen must fade itself first (or set " +
                     "out to none, or leave with close())");
      }

      if (exit.is_replacing && exit.next.Length == 0)
      {
         warn(WHERE, $"{exit.call}() names no next screen");
      }
      else if (exit.is_replacing && manifest is not null && !PlanFiles.names(manifest).Contains(exit.next))
      {
         warn(WHERE, $"next screen {JsonText.repr(exit.next)} is no plan beside the manifest");
      }
   }

   private bool attempt(string where, Action check)
   {
      try
      {
         check();
         return true;
      }
      catch (DocumentError e)
      {
         error(where, e.Message);
         return false;
      }
   }
}
