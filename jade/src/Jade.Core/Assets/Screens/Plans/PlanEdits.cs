using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>The edits of a screen plan. Every change runs inside the document's edit.</summary>
public static class PlanEdits
{
   private const string FADE_STYLE = "fade_style";
   private const string TRANSITIONS = "transitions";
   private const string EXIT = "exit";

   /// <summary>Refuses a name a header cannot use.</summary>
   public static void check_name(object? name)
   {
      if (!PlanFields.is_name(name))
      {
         throw new DocumentError($"a plan's name is snake_case (letters, digits, _), got {JsonText.repr(name)}");
      }
   }

   /// <summary>Names the plan.</summary>
   public static void set_name(Document plan, string name)
   {
      check_name(name);
      plan.data["name"] = name;
   }

   /// <summary>Sets the display mode.</summary>
   public static void set_mode(Document plan, int mode)
   {
      plan.data["mode"] = mode is >= 0 and < ScreenPlan.MODES ? (long)mode
         : throw new DocumentError($"mode is 0-{ScreenPlan.MODES - 1}");
   }

   // -- items -------------------------------------------------------------------------------------------------------

   /// <summary>Adds an item; a new layer takes a free one, a new sheet a free tag.</summary>
   /// <returns>Its place.</returns>
   public static int add_item(Document plan, string section, params (string key, object? value)[] fields)
   {
      JsonArray items = items_of(plan, section);
      List<(string key, object? value)> given = [.. fields];
      bool is_given(string key) => given.Any(f => f.key == key);

      if (section == PlanFields.LAYERS && !is_given("bg"))
      {
         HashSet<int> taken = new ScreenPlan(plan.data).layers.Where(l => !l.is_later).Select(l => l.bg).ToHashSet();
         int bg = Enumerable.Range(0, PlanMemory.LAYERS).FirstOrDefault(b => !taken.Contains(b));
         given.Add(("bg", (long)bg));

         if (!is_given("screen_block"))
         {
            given.Add(("screen_block", (long)(PlanMemory.SCREEN_BLOCKS - 1 - bg)));
         }
      }

      if (section == PlanFields.SHEETS && !is_given("tag"))
      {
         given.Add(("tag", (long)new ScreenPlan(plan.data).sheets.Select(s => s.tag).Append(0).Max() + 1));
      }

      items.Add(PlanFields.new_item(section, given));
      return items.Count - 1;
   }

   /// <summary>Sets a field of an item.</summary>
   public static void set_item(Document plan, string section, int index, string key, object? value)
   {
      JsonArray items = items_of(plan, section);

      if (index < 0 || index >= items.Count)
      {
         throw new DocumentError($"{section} has no item {index} (it has {items.Count})");
      }

      if (items[index] is JsonObject item)
      {
         item[key] = PlanFields.check(section, key, value);
      }
   }

   /// <summary>Removes an item.</summary>
   public static void remove_item(Document plan, string section, int index)
   {
      JsonArray items = items_of(plan, section);

      if (index < 0 || index >= items.Count)
      {
         throw new DocumentError($"{section} has no item {index}");
      }

      items.RemoveAt(index);
   }

   /// <summary>Moves an item up or down; past an end it stays.</summary>
   /// <returns>Its place.</returns>
   public static int move_item(Document plan, string section, int index, int by)
   {
      JsonArray items = items_of(plan, section);
      int to = index + by;

      if (index < 0 || index >= items.Count || to < 0 || to >= items.Count)
      {
         return index;
      }

      (items[index], items[to]) = (items[to], items[index]);
      return to;
   }

   // -- the frame, the fades and the exit ---------------------------------------------------------------------------

   /// <summary>Sets the frame's order.</summary>
   public static void set_steps(Document plan, IReadOnlyList<string> steps)
   {
      List<string> unknown = steps.Where(s => !PlanWords.steps.ContainsKey(s)).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"unknown steps {string.Join(", ", unknown)} (known: " +
                                 $"{string.Join(", ", PlanWords.steps.Keys)})");
      }

      plan.data["steps"] = steps.Count <= PlanWords.max_steps ? new JsonArray(steps)
         : throw new DocumentError($"{steps.Count} steps; a screen's frame has at most {PlanWords.max_steps}");
   }

   /// <summary>Sets a transition: a preset's name or an object.</summary>
   public static void set_transition(Document plan, string which, object? value)
   {
      if (!ScreenPlan.TRANSITIONS.Contains(which))
      {
         throw new DocumentError($"transitions are {string.Join(", ", ScreenPlan.TRANSITIONS)}");
      }

      PlanFade.of(value);

      if (!plan.data.ContainsKey(TRANSITIONS))
      {
         plan.data[TRANSITIONS] = default_transitions();
      }

      plan.data.child_or_new(TRANSITIONS)[which] = value;
   }

   /// <summary>Sets how the fades go on; only what differs from the engine's fade is stored. Null takes it
   /// out.</summary>
   public static void set_fade_style(Document plan, FadeStyle? style)
   {
      if (style?.step is < 0 or > PlanFade.FULL || style?.finish_calls is < 0 or > PlanFade.FULL)
      {
         throw new DocumentError($"{(style.step is < 0 or > PlanFade.FULL ? "step" : "finish_calls")}: 0-{PlanFade.FULL}");
      }

      if (style is not null && !PlanWords.roundings.ContainsKey(style.rounding))
      {
         throw new DocumentError($"alternate is true / false; rounding {string.Join(" or ", PlanWords.roundings.Keys)}");
      }

      FadeStyle known = PlanWords.handheld;
      JsonObject changed = [];

      foreach ((string key, object given, object usual) in new (string, object, object)[]
      {
         ("step", (long)(style ?? known).step, (long)known.step),
         ("finish_calls", (long)(style ?? known).finish_calls, (long)known.finish_calls),
         ("alternate", (style ?? known).is_alternating, known.is_alternating),
         ("rounding", (style ?? known).rounding, known.rounding),
      })
      {
         if (!given.Equals(usual))
         {
            changed[key] = given;
         }
      }

      plan.data.Remove(FADE_STYLE);

      if (changed.Count > 0)
      {
         plan.data[FADE_STYLE] = changed;
      }
   }

   /// <summary>Sets how the screen leaves; the usual way is not stored.</summary>
   public static void set_exit(Document plan, string call, string next = "")
   {
      PlanExit exit = new(call, next);
      JsonObject given = new() { ["call"] = call };

      if (exit.is_replacing && next.Length > 0)
      {
         given["next"] = next;
      }

      PlanExit.check(given);

      if (call == PlanExit.CLOSE)
      {
         plan.data.Remove(EXIT);
      }
      else
      {
         plan.data[EXIT] = given;
      }
   }

   /// <summary>The transitions of a new plan.</summary>
   internal static JsonObject default_transitions()
   {
      JsonObject made = [];
      ScreenPlan none = new([]);

      foreach (string which in ScreenPlan.TRANSITIONS)
      {
         made[which] = none.transition(which);
      }

      return made;
   }

   private static JsonArray items_of(Document plan, string section)
   {
      if (!PlanFields.SECTIONS.Contains(section))
      {
         throw new DocumentError($"no section {JsonText.repr(section)} (known: {string.Join(", ", PlanFields.SECTIONS)})");
      }

      return !plan.data.ContainsKey(section) ? plan.data.array_or_new(section)
         : plan.data.array(section) ?? throw new DocumentError($"{section} is not a list; fix the file by hand");
   }
}
