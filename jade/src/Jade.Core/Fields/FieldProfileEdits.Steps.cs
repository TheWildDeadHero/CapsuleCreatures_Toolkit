using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Fields;

/// <summary>A check the runner makes after a step.</summary>
/// <param name="item">Which one.</param>
/// <param name="hook">The function of the game's it calls, or null.</param>
public sealed record StepCheck(string item, string? hook);

/// <content>What the runner checks after a step, and what happens around scripts.</content>
public static partial class FieldProfileEdits
{
   /// <summary>The check that takes the field's event: it is always there, once.</summary>
   public const string EVENT = "event";

   private const string STEPS_KEY = "step_events";
   private const string ORDER_KEY = "order";
   private const string NO_STEP_KEY = "no_step_on";
   private const string SCRIPTS_KEY = "scripts";
   private const string CELLS_KEY = "field_cells";
   private const string SPOTTERS_STOP = "spotters_stop";

   /// <summary>The hooks around a script.</summary>
   public static IReadOnlyList<string> script_hooks { get; } = ["start", "end", "stop", "release"];

   /// <summary>The moves of behaviors that can leave a step out.</summary>
   public static IReadOnlyList<string> moves { get; } = WorldSettings.BEHAVIOR_KINDS.Skip(1).ToList();

   /// <summary>The checks, in the order the runner makes them.</summary>
   public static List<StepCheck> step_order(JsonObject profile)
   {
      IEnumerable<object?> order = profile.child(STEPS_KEY) is JsonObject steps
         ? steps.array(ORDER_KEY) ?? []
         : FieldProfile.default_steps;
      return order.Select(item => item switch
      {
         string plain => new StepCheck(plain, null),
         JsonObject { Count: 1 } hooked => new StepCheck(hooked.Keys.First(), hook_name(hooked.Values.First())),
         _ => null,
      }).OfType<StepCheck>().ToList();
   }

   /// <summary>The moves after which no step is counted.</summary>
   public static List<string> no_step_on(JsonObject profile)
   {
      return profile.child(STEPS_KEY)?.array(NO_STEP_KEY)?.OfType<string>().ToList() ?? [];
   }

   /// <summary>Adds a check at the end; the event only changes its hook.</summary>
   /// <returns>Its place.</returns>
   public static int add_step(JsonObject profile, string item, string? hook)
   {
      List<StepCheck> order = step_order(profile);
      int at = item == EVENT ? order.FindIndex(o => o.item == EVENT) : -1;

      if (at >= 0)
      {
         order[at] = new StepCheck(item, hook);
      }
      else if (hook is null && order.Any(o => o.item == item))
      {
         throw new DocumentError($"{JsonText.repr(item)} is already in the step events");
      }
      else
      {
         at = order.Count;
         order.Add(new StepCheck(item, hook));
      }

      write_steps(profile, order, no_step_on(profile));
      return at;
   }

   /// <summary>Removes a check; the event stays.</summary>
   public static void remove_step(JsonObject profile, int index)
   {
      List<StepCheck> order = step_order(profile);

      if (index < 0 || index >= order.Count)
      {
         throw new DocumentError($"no step item {index + 1}");
      }

      if (order[index].item == EVENT)
      {
         throw new DocumentError("the field's event is taken exactly once: move it, or give it a hook");
      }

      order.RemoveAt(index);
      write_steps(profile, order, no_step_on(profile));
   }

   /// <summary>Moves a check.</summary>
   /// <returns>Its new place.</returns>
   public static int move_step(JsonObject profile, int index, int by)
   {
      List<StepCheck> order = step_order(profile);
      int to = index + by;

      if (index < 0 || index >= order.Count || to < 0 || to >= order.Count)
      {
         return index;
      }

      (order[index], order[to]) = (order[to], order[index]);
      write_steps(profile, order, no_step_on(profile));
      return to;
   }

   /// <summary>Sets the moves after which no step is counted.</summary>
   public static void set_no_step_on(JsonObject profile, IReadOnlyList<string> kinds)
   {
      write_steps(profile, step_order(profile), kinds);
   }

   private static void write_steps(JsonObject profile, List<StepCheck> order, IReadOnlyList<string> kinds)
   {
      JsonArray written = new(order.Select(object (check) => check switch
      {
         { hook: null } when FieldProfile.step_items.Contains(check.item) => check.item,
         { hook: string name } when FieldProfile.step_hooks.TryGetValue(check.item, out string? prefix) =>
            new JsonObject { [check.item] = hook(prefix, name) },
         _ => throw new DocumentError(
            $"{JsonText.repr(check.item)}: one of {string.Join(", ", FieldProfile.step_items)}, or " +
            $"{string.Join(", ", FieldProfile.step_hooks.Keys)} with a hook"),
      }));

      if (!kinds.All(moves.Contains))
      {
         throw new DocumentError($"no_step_on: one of {string.Join(", ", moves)}");
      }

      if (kinds.Count == 0 && written.SequenceEqual(FieldProfile.default_steps))
      {
         profile.Remove(STEPS_KEY);
         return;
      }

      JsonObject steps = new() { [ORDER_KEY] = written };

      if (kinds.Count > 0)
      {
         steps[NO_STEP_KEY] = new JsonArray(moves.Where(kinds.Contains));
      }

      profile[STEPS_KEY] = steps;
   }

   // -- scripts ---------------------------------------------------------------------------------------------------

   /// <summary>A hook around a script, or null.</summary>
   public static string? script_hook(JsonObject profile, string key)
   {
      JsonObject? scripts = profile.child(SCRIPTS_KEY);
      return scripts?.ContainsKey(key) == true ? hook_name(scripts.get(key)) : null;
   }

   /// <summary>Whether the group of a spotter whose script ended stops spotting.</summary>
   public static bool spotters_stop(JsonObject profile)
   {
      return Rules.is_set(profile.child(SCRIPTS_KEY)?.get(SPOTTERS_STOP));
   }

   /// <summary>Sets a hook around a script; null or empty: none.</summary>
   public static void set_script_hook(JsonObject profile, string key, string? name)
   {
      if (!script_hooks.Contains(key))
      {
         throw new DocumentError($"the scripts have no hook {JsonText.repr(key)} in the engine in use");
      }

      edit_section(profile, SCRIPTS_KEY, key,
                   string.IsNullOrEmpty(name) ? null : hook(FieldProfile.hooks_of[key], name));
   }

   /// <summary>Sets whether the group of a spotter whose script ended stops spotting.</summary>
   public static void set_spotters_stop(JsonObject profile, bool on)
   {
      edit_section(profile, SCRIPTS_KEY, SPOTTERS_STOP, on ? true : null);
   }

   /// <summary>The function that translates what a script changes on the map, or null.</summary>
   public static string? cell_hook(JsonObject profile, string key)
   {
      return profile.child(CELLS_KEY)?.text(key) is string named ? hook_name(named) : null;
   }

   /// <summary>Sets the function that translates what a script changes on the map; null or empty: none.</summary>
   public static void set_cell_hook(JsonObject profile, string key, string? name)
   {
      if (!FieldProfile.cell_hooks.Contains(key))
      {
         throw new DocumentError($"the map edits have no hook {JsonText.repr(key)}");
      }

      edit_section(profile, CELLS_KEY, key, string.IsNullOrEmpty(name) ? null : hook(FieldProfile.hooks_of[key], name));
   }

   /// <summary>Writes a key of a section; an empty section goes.</summary>
   private static void edit_section(JsonObject profile, string section, string key, object? value)
   {
      JsonObject edited = profile.child_or_new(section);
      put(edited, key, value);

      if (edited.Count == 0)
      {
         profile.Remove(section);
      }
   }
}
