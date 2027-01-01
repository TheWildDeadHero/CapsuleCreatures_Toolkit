using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>What the frame's checks say about a field profile.</summary>
public sealed partial class FieldProfile
{
   /// <summary>The profile's schema.</summary>
   public const string SCHEMA = "capsule.field/1";

   /// <summary>Ends the frame.</summary>
   public const string END = "end";

   /// <summary>Starts an item that calls a function of the game's.</summary>
   public const string HOOK = "hook:";

   /// <summary>Starts a condition that asks a function of the game's.</summary>
   public const string HOOK_IF = "hook_if:";

   /// <summary>Negates a condition.</summary>
   public const string NOT = "!";

   /// <summary>Starts an item that runs a part.</summary>
   public const string PART = "part:";

   /// <summary>Key of a choice's branches.</summary>
   public const string FIRST = "first";

   /// <summary>Key of a branch's condition.</summary>
   public const string WHEN = "when";

   /// <summary>Key of a branch's items.</summary>
   public const string DO = "do";

   /// <summary>Key of the last branch's items, run when no condition held.</summary>
   public const string ELSE = "else";

   /// <summary>Levels of a whole fade.</summary>
   public const int FADE_FULL = 16;

   /// <summary>Highest number of frames or calls.</summary>
   public const int MAX_FRAMES = 255;

   /// <summary>The stage that runs only while a script does, and the hook of a script that gives the field
   /// back.</summary>
   private const string RELEASE = "release";
   private const string RELEASE_NEEDS = "script_running";

   /// <summary>The stage that steps the fade.</summary>
   private const string FADE_STAGE = "fade";

   /// <summary>The stage that takes the walker's input.</summary>
   private const string FIELD_STAGE = "field";

   private const string LINEAR = "linear";
   private const string STEPPED = "stepped";
   private const string EVENT = "event";
   private const string ENGINE = "engine";

   /// <summary>The runner's stages.</summary>
   public static IReadOnlyList<string> stages { get; } =
   [
      "script_frame", "timer", "transition", "text_layer", "script", "field_held", RELEASE, FIELD_STAGE, "take_event",
      "field_effects", "parallel", "screen", "darkness", "banner", "timer_draw", FADE_STAGE, "sprites", "map",
   ];

   /// <summary>The runner's conditions.</summary>
   public static IReadOnlyList<string> conditions { get; } =
      ["field_locked", "previewing", RELEASE_NEEDS, "transitioning"];

   /// <summary>The styles of a fade.</summary>
   public static IReadOnlyList<string> fade_styles { get; } = [LINEAR, STEPPED];

   /// <summary>How a warp enters and leaves a door: the runner's own way, then the other.</summary>
   public static IReadOnlyDictionary<string, (string own, string other)> warp_choices { get; } =
      new Dictionary<string, (string, string)>
      {
         ["door_enter"] = ("toward", "walk_up"), ["exit_door"] = ("door_data", "walk_down"),
      };

   /// <summary>The checks after a step.</summary>
   public static IReadOnlyList<string> step_items { get; } =
      ["spotter", "on_frame", EVENT, "expiry", "trigger", "frame_trigger"];

   /// <summary>The checks after a step that call a function of the game's, with how its name starts.</summary>
   public static IReadOnlyDictionary<string, string> step_hooks { get; } = new OrderedDictionary<string, string>
   {
      ["on_step"] = "hook_script:", ["check"] = HOOK, [EVENT] = "hook_event:",
   };

   /// <summary>The checks of a profile that states none.</summary>
   public static IReadOnlyList<string> default_steps { get; } = [EVENT, "expiry", "trigger"];

   /// <summary>How the other functions of the game's start, by where they stand.</summary>
   public static IReadOnlyDictionary<string, string> hooks_of { get; } = new Dictionary<string, string>
   {
      ["start"] = "hook_start:", ["end"] = HOOK, ["stop"] = HOOK_IF, ["intent"] = "hook_intent:",
      ["starting"] = "hook_warp:", [RELEASE] = HOOK, ["metatile"] = "hook_metatile:", ["movement"] = "hook_movement:",
   };

   /// <summary>The functions that translate what a script changes on the map.</summary>
   public static IReadOnlyList<string> cell_hooks { get; } = ["metatile", "movement"];

   private static readonly HashSet<string> file_keys =
      ["schema", "frame", "parts", "fade", "warp", "step_events", "scripts", "intent", "field_cells",
       "editor"];
   private static readonly HashSet<string> linear_keys = ["style", "frames"];
   private static readonly HashSet<string> stepped_keys =
      ["style", "delta", "alternate", "hold", "from_shown", "first_at_once"];
   private static readonly HashSet<string> warp_keys =
   [
      "door_enter", "leave", "covered_until", "load_frames", "on_load_frame", "arrive_with", "arrive", "fade_in",
      "exit_door", "exit_hook", "field_runs", "starting",
   ];
   private static readonly HashSet<string> step_keys = ["order", "no_step_on"];
   private static readonly HashSet<string> script_keys = ["start", "end", "stop", RELEASE, "spotters_stop"];

   private readonly OrderedDictionary<string, bool> plain = [];
   private readonly OrderedDictionary<string, string> kinds = [];
   private readonly HashSet<string> parts = [];

   private FieldProfile()
   {
   }

   /// <summary>The functions the game defines for the frame and its warps; true: it answers a condition.</summary>
   public IReadOnlyDictionary<string, bool> hooks => plain;

   /// <summary>The functions with arguments of their own, and what each is for.</summary>
   public IReadOnlyDictionary<string, string> typed_hooks => kinds;

   /// <summary>Whether a stage takes the walker's input.</summary>
   public bool uses_intent { get; private set; }

   /// <summary>Whether the frame steps the fade itself.</summary>
   public bool steps_fade { get; private set; }

   /// <summary>Whether a function or part of the game's can have a name.</summary>
   public static bool is_name(string name) => lower_case().IsMatch(name);

   /// <summary>Checks a profile as the build does.</summary>
   /// <param name="data">The file.</param>
   /// <param name="where">Its name in messages.</param>
   /// <exception cref="ManifestError">It breaks a rule.</exception>
   public static FieldProfile check(object? data, string where)
   {
      JsonObject file = data as JsonObject ?? throw new ManifestError($"{where}: an object");
      check_keys(file, file_keys, where, "");

      if (file.text("schema") != SCHEMA)
      {
         throw new ManifestError($"{where}: schema is not {SCHEMA}");
      }

      if (!file.ContainsKey("frame"))
      {
         throw new ManifestError($"{where}: no \"frame\"");
      }

      FieldProfile found = new();
      found.check_parts(file.get("parts", new JsonObject()), $"{where}: parts");
      found.check_items(file.get("frame"), $"{where}: frame", [], false);

      if (file.ContainsKey("fade"))
      {
         check_fade(file.get("fade"), $"{where}: fade");
      }

      found.check_warp(file.get("warp", new JsonObject()), $"{where}: warp");
      found.check_steps(file.get("step_events", new JsonObject { ["order"] = new JsonArray(default_steps) }),
                        $"{where}: step_events");
      found.check_scripts(file.get("scripts", new JsonObject()), $"{where}: scripts");
      found.check_cells(file.get("field_cells", new JsonObject()), $"{where}: field_cells");

      if (file.ContainsKey("intent"))
      {
         found.typed_hook(file.get("intent"), "intent", hooks_of["intent"], $"{where}: intent");
      }

      return found;
   }

   // -- hooks -----------------------------------------------------------------------------------------------------

   private static string name_of(string text, string prefix, string where)
   {
      string name = text[prefix.Length..];
      return is_name(name) ? name : throw new ManifestError(
         $"{where}: hook name {JsonText.repr(name)} is not a lower-case identifier");
   }

   private void note_hook(string name, bool is_condition, string where)
   {
      if (kinds.ContainsKey(name))
      {
         throw new ManifestError($"{where}: hook {JsonText.repr(name)} is already used as another kind of hook");
      }

      if (!plain.TryAdd(name, is_condition) && plain[name] != is_condition)
      {
         throw new ManifestError($"{where}: hook {JsonText.repr(name)} is used both as a hook and as a condition");
      }
   }

   private void plain_hook(object? text, bool is_condition, string where)
   {
      string prefix = is_condition ? HOOK_IF : HOOK;

      if (text is not string given || !given.StartsWith(prefix, StringComparison.Ordinal))
      {
         throw new ManifestError($"{where}: \"{prefix}NAME\"");
      }

      note_hook(name_of(given, prefix, where), is_condition, where);
   }

   private void typed_hook(object? text, string kind, string prefix, string where)
   {
      if (text is not string given || !given.StartsWith(prefix, StringComparison.Ordinal))
      {
         throw new ManifestError($"{where}: \"{prefix}NAME\"");
      }

      string name = name_of(given, prefix, where);

      if (plain.ContainsKey(name) || (!kinds.TryAdd(name, kind) && kinds[name] != kind))
      {
         throw new ManifestError($"{where}: hook {JsonText.repr(name)} is already used as another kind of hook");
      }
   }

   // -- the frame -------------------------------------------------------------------------------------------------

   private void check_parts(object? raw, string where)
   {
      if (raw is not JsonObject listed)
      {
         throw new ManifestError($"{where}: an object of named lists of items");
      }

      foreach ((string name, object? items) in listed)
      {
         string here = $"{where}.{name}";

         if (!is_name(name))
         {
            throw new ManifestError($"{here}: part name {JsonText.repr(name)} is not a lower-case identifier");
         }

         check_items(items, here, [], true);
         parts.Add(name);
      }
   }

   /// <param name="raw">The items.</param>
   /// <param name="where">Their place in messages.</param>
   /// <param name="held">The conditions that hold here.</param>
   /// <param name="is_part">Whether they are in a part.</param>
   private void check_items(object? raw, string where, HashSet<string> held, bool is_part)
   {
      if (raw is not JsonArray items)
      {
         throw new ManifestError($"{where}: a list of items");
      }

      for (int i = 0; i < items.Count; i++)
      {
         string here = $"{where}[{i}]";

         switch (items[i])
         {
            case END when is_part:
               throw new ManifestError($"{here}: a part does not end the frame");
            case END when i != items.Count - 1:
               throw new ManifestError($"{here}: \"end\" is the last item of its list");
            case END:
               break;
            case string item when item.StartsWith(HOOK, StringComparison.Ordinal):
               note_hook(name_of(item, HOOK, here), false, here);
               break;
            case string item when item.StartsWith(PART, StringComparison.Ordinal):
               check_part_item(name_of(item, PART, here), here, is_part);
               break;
            case string item:
               check_stage(item, here, held);
               break;
            case JsonObject { Count: 1 } choice when choice.ContainsKey(FIRST):
               check_choice(choice.get(FIRST), $"{here}.first", held, is_part);
               break;
            default:
               throw new ManifestError(
                  $"{here}: a stage, \"hook:NAME\", \"part:NAME\", \"end\" or {{\"first\": [...]}}");
         }
      }
   }

   private void check_part_item(string name, string where, bool is_part)
   {
      if (is_part)
      {
         throw new ManifestError($"{where}: a part runs no part");
      }

      if (!parts.Contains(name))
      {
         throw new ManifestError($"{where}: no part {JsonText.repr(name)} in \"parts\"");
      }

      uses_intent = true;
   }

   private void check_stage(string item, string where, HashSet<string> held)
   {
      if (!stages.Contains(item))
      {
         throw new ManifestError($"{where}: unknown stage {JsonText.repr(item)}");
      }

      if (item == RELEASE && !held.Contains(RELEASE_NEEDS))
      {
         throw new ManifestError($"{where}: \"{RELEASE}\" runs only inside a branch when \"{RELEASE_NEEDS}\"");
      }

      uses_intent |= item == FIELD_STAGE;
      steps_fade |= item == FADE_STAGE;
   }

   private void check_choice(object? raw, string where, HashSet<string> held, bool is_part)
   {
      if (raw is not JsonArray { Count: > 0 } branches)
      {
         throw new ManifestError($"{where}: a non-empty list of branches");
      }

      for (int i = 0; i < branches.Count; i++)
      {
         string here = $"{where}[{i}]";

         if (branches[i] is JsonObject { Count: 1 } otherwise && otherwise.ContainsKey(ELSE))
         {
            if (i != branches.Count - 1)
            {
               throw new ManifestError($"{here}: \"else\" is the last branch");
            }

            check_items(otherwise.get(ELSE), $"{here}.else", held, is_part);
         }
         else if (branches[i] is JsonObject { Count: 2 } branch && branch.ContainsKey(WHEN) && branch.ContainsKey(DO))
         {
            (string condition, bool is_negated) = check_condition(branch.get(WHEN), $"{here}.when");
            check_items(branch.get(DO), $"{here}.do", is_negated ? held : [.. held, condition], is_part);
         }
         else
         {
            throw new ManifestError($"{here}: {{\"when\": ..., \"do\": [...]}} or, last, {{\"else\": [...]}}");
         }
      }
   }

   private (string condition, bool is_negated) check_condition(object? raw, string where)
   {
      string text = raw as string ?? throw new ManifestError($"{where}: a condition is a string");
      bool is_negated = text.StartsWith(NOT, StringComparison.Ordinal);
      string bare = is_negated ? text[NOT.Length..] : text;

      if (bare.StartsWith(HOOK_IF, StringComparison.Ordinal))
      {
         note_hook(name_of(bare, HOOK_IF, where), true, where);
      }
      else if (!conditions.Contains(bare))
      {
         throw new ManifestError($"{where}: unknown condition {JsonText.repr(bare)} (one of " +
                                 $"{string.Join(", ", conditions)}, or {HOOK_IF}NAME)");
      }

      return (bare, is_negated);
   }

   // -- fade, warp, steps, scripts --------------------------------------------------------------------------------

   private static void check_fade(object? raw, string where)
   {
      if (raw is not JsonObject fade || !fade_styles.holds(fade.get("style")))
      {
         throw new ManifestError($"{where}: an object whose style is one of {string.Join(", ", fade_styles)}");
      }

      bool is_linear = fade.text("style") == LINEAR;
      check_keys(fade, is_linear ? linear_keys : stepped_keys, where, $" for a {fade.text("style")} fade");

      if (is_linear)
      {
         number(fade.get("frames", 0L), 0, MAX_FRAMES, $"{where}.frames");
         return;
      }

      if (!fade.ContainsKey("delta"))
      {
         throw new ManifestError($"{where}: a stepped fade needs \"delta\"");
      }

      number(fade.get("delta"), 1, FADE_FULL, $"{where}.delta");
      number(fade.get("hold", 0L), 0, MAX_FRAMES, $"{where}.hold");

      foreach (string key in (string[])["alternate", "from_shown", "first_at_once"])
      {
         flag(fade.get(key, false), $"{where}.{key}");
      }
   }

   private void check_warp(object? raw, string where)
   {
      JsonObject warp = raw as JsonObject ?? throw new ManifestError($"{where}: an object");
      check_keys(warp, warp_keys, where, "");

      foreach ((string key, (string own, string other)) in warp_choices)
      {
         object? value = warp.get(key, own);

         if (value is not string text || (text != own && text != other))
         {
            throw new ManifestError($"{where}.{key}: \"{own}\" or \"{other}\"");
         }
      }

      foreach ((string key, bool is_condition) in (ReadOnlySpan<(string, bool)>)
                  [("leave", false), ("covered_until", true), ("arrive", false)])
      {
         JsonArray items = warp.get(key, new JsonArray()) as JsonArray ??
                           throw new ManifestError($"{where}.{key}: a list");

         for (int i = 0; i < items.Count; i++)
         {
            plain_hook(items[i], is_condition, $"{where}.{key}[{i}]");
         }
      }

      int frames = number(warp.get("load_frames", 0L), 0, MAX_FRAMES, $"{where}.load_frames");
      check_load_frames(warp.get("on_load_frame", new JsonObject()), frames, where);

      if (warp.get("arrive_with", ENGINE) is not ENGINE)
      {
         plain_hook(warp.get("arrive_with"), false, $"{where}.arrive_with");
      }

      if (warp.get("fade_in") is object slow)
      {
         if (slow is not JsonObject { Count: 2 } fade_in || !fade_in.ContainsKey(WHEN) || !fade_in.ContainsKey("step"))
         {
            throw new ManifestError($"{where}.fade_in: {{\"when\": \"hook_if:NAME\", \"step\": N}}");
         }

         plain_hook(fade_in.get(WHEN), true, $"{where}.fade_in.when");
         number(fade_in.get("step"), 1, FADE_FULL, $"{where}.fade_in.step");
      }

      if (warp.get("exit_hook") is object exit)
      {
         plain_hook(exit, true, $"{where}.exit_hook");
      }

      flag(warp.get("field_runs", false), $"{where}.field_runs");

      if (warp.get("starting") is object starting)
      {
         typed_hook(starting, "warp_start", hooks_of["starting"], $"{where}.starting");
      }
   }

   private void check_load_frames(object? raw, int frames, string where)
   {
      if (raw is not JsonObject hooked)
      {
         throw new ManifestError($"{where}.on_load_frame: an object of frame numbers");
      }

      foreach ((string key, object? hook) in hooked)
      {
         string here = $"{where}.on_load_frame[{key}]";

         if (key.Length == 0 || !key.All(char.IsAsciiDigit) || !(int.TryParse(key, out int frame) && frame >= 1 &&
                                                                 frame <= frames))
         {
            throw new ManifestError($"{here}: a covered frame, 1 to load_frames ({frames})");
         }

         plain_hook(hook, false, here);
      }
   }

   private void check_steps(object? raw, string where)
   {
      if (raw is not JsonObject steps || !steps.Keys.All(step_keys.Contains) || !steps.ContainsKey("order"))
      {
         throw new ManifestError($"{where}: {{\"order\": [...], \"no_step_on\": [...]}}");
      }

      if (steps.get("order") is not JsonArray { Count: > 0 } order)
      {
         throw new ManifestError($"{where}.order: a non-empty list");
      }

      List<string> names = [];

      for (int i = 0; i < order.Count; i++)
      {
         string here = $"{where}.order[{i}]";

         if (order[i] is string item && step_items.Contains(item))
         {
            names.Add(item);
         }
         else if (order[i] is JsonObject { Count: 1 } hooked && step_hooks.ContainsKey(hooked.Keys.First()))
         {
            string key = hooked.Keys.First();
            typed_hook(hooked.get(key), key == "on_step" ? "step_script" : key, step_hooks[key], here);
            names.Add(key);
         }
         else
         {
            throw new ManifestError($"{here}: one of {string.Join(", ", step_items)}, or " +
                                    "{\"on_step\" | \"check\" | \"event\": HOOK}");
         }
      }

      // Only the checks that are the game's own functions may stand there several times.
      if (names.Find(n => names.Count(other => other == n) > 1 && (n == EVENT || !step_hooks.ContainsKey(n)))
             is string twice)
      {
         throw new ManifestError($"{where}.order: {JsonText.repr(twice)} more than once");
      }

      if (!names.Contains(EVENT))
      {
         throw new ManifestError($"{where}.order: \"event\" exactly once (the field's event is taken there)");
      }

      List<string> moves = WorldSettings.BEHAVIOR_KINDS.Skip(1).ToList();

      if (steps.get("no_step_on", new JsonArray()) is not JsonArray kinds_without || !kinds_without.All(moves.holds))
      {
         throw new ManifestError($"{where}.no_step_on: a list of {string.Join(", ", moves)}");
      }
   }

   private void check_scripts(object? raw, string where)
   {
      if (raw is not JsonObject scripts || !scripts.Keys.All(script_keys.Contains))
      {
         throw new ManifestError(
            $"{where}: an object of {string.Join(", ", script_keys.Order(StringComparer.Ordinal))}");
      }

      foreach (string key in (string[])["start", "end"])
      {
         if (scripts.ContainsKey(key))
         {
            typed_hook(scripts.get(key), $"script_{key}", hooks_of[key], $"{where}.{key}");
         }
      }

      if (scripts.ContainsKey("stop"))
      {
         plain_hook(scripts.get("stop"), true, $"{where}.stop");
      }

      if (scripts.ContainsKey(RELEASE))
      {
         plain_hook(scripts.get(RELEASE), false, $"{where}.{RELEASE}");
      }

      flag(scripts.get("spotters_stop", false), $"{where}.spotters_stop");
   }

   private void check_cells(object? raw, string where)
   {
      if (raw is not JsonObject cells || !cells.Keys.All(cell_hooks.Contains))
      {
         throw new ManifestError($"{where}: an object of {string.Join(", ", cell_hooks)}");
      }

      foreach (string key in cell_hooks.Where(cells.ContainsKey))
      {
         typed_hook(cells.get(key), key, hooks_of[key], $"{where}.{key}");
      }
   }

   // -- values ----------------------------------------------------------------------------------------------------

   private static void check_keys(JsonObject given, HashSet<string> allowed, string where, string of_what)
   {
      List<string> unknown = given.Keys.Where(k => !allowed.Contains(k)).Order(Text.PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: unknown keys {JsonText.repr(new JsonArray(unknown))}{of_what}");
      }
   }

   private static int number(object? value, int low, int high, string where)
   {
      return value is long given && given >= low && given <= high ? (int)given : throw new ManifestError(
         $"{where}: a whole number from {low} to {high}");
   }

   private static void flag(object? value, string where)
   {
      if (value is not bool)
      {
         throw new ManifestError($"{where}: true or false");
      }
   }

   [GeneratedRegex("^[a-z_][a-z0-9_]*$")]
   private static partial Regex lower_case();
}
