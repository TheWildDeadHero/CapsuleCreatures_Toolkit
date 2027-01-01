using System.Globalization;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Fields;

/// <summary>A profile's fade and warp, and the hook on the walker's input.</summary>
public static partial class FieldProfileEdits
{
   /// <summary>Key of a fade's style.</summary>
   public const string STYLE = "style";

   /// <summary>Key of the covered frames of a warp.</summary>
   public const string LOAD_FRAMES = "load_frames";

   /// <summary>Key of the hooks on them.</summary>
   public const string ON_LOAD_FRAME = "on_load_frame";

   /// <summary>Key of whether the field runs in every phase of a warp.</summary>
   public const string FIELD_RUNS = "field_runs";

   /// <summary>Key of the slower fade-in.</summary>
   public const string FADE_IN = "fade_in";

   /// <summary>Key of its step.</summary>
   public const string FADE_IN_STEP = "step";

   private const string FADE_KEY = "fade";
   private const string WARP_KEY = "warp";
   private const string INTENT_KEY = "intent";
   private const string STARTING = "starting";
   private const string DELTA = "delta";
   private const long NEW_DELTA = 2;

   /// <summary>A fade's numbers, and the style that has them.</summary>
   public static IReadOnlyDictionary<string, string> fade_numbers { get; } = new OrderedDictionary<string, string>
   {
      ["frames"] = "linear", [DELTA] = "stepped", ["hold"] = "stepped",
   };

   /// <summary>A stepped fade's switches.</summary>
   public static IReadOnlyList<string> fade_flags { get; } = ["alternate", "from_shown", "first_at_once"];

   /// <summary>A warp's lists of hooks; true: they are conditions.</summary>
   public static IReadOnlyDictionary<string, bool> warp_lists { get; } = new OrderedDictionary<string, bool>
   {
      ["leave"] = false, ["covered_until"] = true, ["arrive"] = false,
   };

   /// <summary>A warp's single hooks; true: it is a condition.</summary>
   public static IReadOnlyDictionary<string, bool> warp_hooks { get; } = new OrderedDictionary<string, bool>
   {
      ["arrive_with"] = false, ["exit_hook"] = true,
   };

   // -- fade ------------------------------------------------------------------------------------------------------

   /// <summary>The fade, or null for the runner's own.</summary>
   public static JsonObject? fade(JsonObject profile) => profile.child(FADE_KEY);

   /// <summary>Chooses the fade's style; null: the runner's own fade.</summary>
   public static void set_fade_style(JsonObject profile, string? style)
   {
      if (style is null)
      {
         profile.Remove(FADE_KEY);
         return;
      }

      if (!FieldProfile.fade_styles.Contains(style))
      {
         throw new DocumentError($"a fade's style is one of {string.Join(", ", FieldProfile.fade_styles)}");
      }

      if (fade(profile)?.text(STYLE) != style)
      {
         JsonObject made = new() { [STYLE] = style };

         if (style == fade_numbers[DELTA])
         {
            made[DELTA] = NEW_DELTA;
         }

         profile[FADE_KEY] = made;
      }
   }

   /// <summary>Sets a number or a switch of the fade.</summary>
   public static void set_fade_value(JsonObject profile, string key, object value)
   {
      JsonObject current = fade(profile) ?? throw new DocumentError("choose the fade's style first");
      string? wanted = fade_numbers.GetValueOrDefault(key) ?? (fade_flags.Contains(key) ? fade_numbers[DELTA] : null);

      if (wanted != current.text(STYLE))
      {
         throw new DocumentError($"a {Rules.text_of(current.get(STYLE))} fade has no {JsonText.repr(key)}");
      }

      if (key == DELTA || Rules.is_set(value))
      {
         current[key] = value;
      }
      else
      {
         current.Remove(key);
      }
   }

   // -- hooks -----------------------------------------------------------------------------------------------------

   /// <summary>The name in a hook, without what it starts with.</summary>
   public static string hook_name(object? text) => text is string given ? given[(given.IndexOf(':') + 1)..] : "";

   private static string hook(string prefix, string name)
   {
      string bare = name.Trim();
      return bare.Length > 0 && !bare.Contains(':') && !bare.Any(char.IsWhiteSpace)
         ? prefix + bare
         : throw new DocumentError($"{JsonText.repr(name)}: a hook is named by a plain function name");
   }

   private static string prefix_of(bool is_condition) => is_condition ? FieldProfile.HOOK_IF : FieldProfile.HOOK;

   private static void put(JsonObject into, string key, object? value)
   {
      if (value is null)
      {
         into.Remove(key);
      }
      else
      {
         into[key] = value;
      }
   }

   /// <summary>The hook that changes the walker's input, or null.</summary>
   public static string? intent(JsonObject profile)
   {
      return profile.text(INTENT_KEY) is string text ? hook_name(text) : null;
   }

   /// <summary>Sets the hook that changes the walker's input; null or empty: none.</summary>
   public static void set_intent(JsonObject profile, string? name)
   {
      put(profile, INTENT_KEY, string.IsNullOrEmpty(name) ? null : hook(FieldProfile.hooks_of[INTENT_KEY], name));
   }

   // -- warp ------------------------------------------------------------------------------------------------------

   /// <summary>The warp's settings; empty: all are the runner's own.</summary>
   public static JsonObject warp(JsonObject profile) => profile.child(WARP_KEY) ?? [];

   /// <summary>Changes the warp and leaves it out when nothing is set in it.</summary>
   private static void edit_warp(JsonObject profile, Action<JsonObject> change)
   {
      JsonObject live = profile.child_or_new(WARP_KEY);
      change(live);

      if (live.Count == 0)
      {
         profile.Remove(WARP_KEY);
      }
   }

   /// <summary>Chooses how a warp enters or leaves a door.</summary>
   public static void set_warp_choice(JsonObject profile, string key, string value)
   {
      if (!FieldProfile.warp_choices.TryGetValue(key, out (string own, string other) ways) ||
          (value != ways.own && value != ways.other))
      {
         string offered = ways.own is null ? "" : $"{ways.own}, {ways.other}";
         throw new DocumentError($"{JsonText.repr(key)} is one of {offered}");
      }

      edit_warp(profile, warp => put(warp, key, value == ways.own ? null : value));
   }

   /// <summary>Sets a list of hooks of the warp.</summary>
   public static void set_warp_hooks(JsonObject profile, string key, IReadOnlyList<string> names)
   {
      if (!warp_lists.TryGetValue(key, out bool is_condition))
      {
         throw new DocumentError($"the warp has no hook list {JsonText.repr(key)}");
      }

      JsonArray texts = new(names.Select(n => hook(prefix_of(is_condition), n)));
      edit_warp(profile, warp => put(warp, key, texts.Count > 0 ? texts : null));
   }

   /// <summary>Sets a hook of the warp; null or empty: none.</summary>
   public static void set_warp_hook(JsonObject profile, string key, string? name)
   {
      if (!warp_hooks.TryGetValue(key, out bool is_condition))
      {
         throw new DocumentError($"the warp has no hook {JsonText.repr(key)}");
      }

      edit_warp(profile, warp => put(warp, key,
                                     string.IsNullOrEmpty(name) ? null : hook(prefix_of(is_condition), name)));
   }

   /// <summary>Sets the frames a warp stays covered before it loads.</summary>
   public static void set_load_frames(JsonObject profile, int frames)
   {
      if (frames is < 0 or > FieldProfile.MAX_FRAMES)
      {
         throw new DocumentError($"load frames: 0 to {FieldProfile.MAX_FRAMES}");
      }

      List<int> beyond =
         warp(profile).child(ON_LOAD_FRAME)?.Keys.Select(frame_number).Where(n => n > frames).ToList() ?? [];

      if (beyond.Count > 0)
      {
         throw new DocumentError($"covered frame {beyond.Max()} has a hook: clear it first");
      }

      edit_warp(profile, warp => put(warp, LOAD_FRAMES, frames > 0 ? (long)frames : null));
   }

   /// <summary>Sets the hook on a covered frame, from 1; null or empty: none.</summary>
   public static void set_load_frame_hook(JsonObject profile, int frame, string? name)
   {
      long frames = warp(profile).integer(LOAD_FRAMES, 0);

      if (frame < 1 || frame > frames)
      {
         throw new DocumentError($"a covered frame is 1 to the load frames ({frames})");
      }

      edit_warp(profile, warp =>
      {
         JsonObject hooks = warp.child(ON_LOAD_FRAME) ?? [];
         put(hooks, frame.ToString(CultureInfo.InvariantCulture),
             string.IsNullOrEmpty(name) ? null : hook(FieldProfile.HOOK, name));
         JsonObject sorted = [];

         foreach ((string key, object? value) in hooks.OrderBy(h => frame_number(h.Key)))
         {
            sorted[key] = value;
         }

         put(warp, ON_LOAD_FRAME, sorted.Count > 0 ? sorted : null);
      });
   }

   private static int frame_number(string key) => int.TryParse(key, out int number) ? number : 0;

   /// <summary>Sets whether the field runs in every phase of a warp.</summary>
   public static void set_field_runs(JsonObject profile, bool on)
   {
      edit_warp(profile, warp => put(warp, FIELD_RUNS, on ? true : null));
   }

   /// <summary>Sets the condition of the slower fade-in and its step; null or empty: none.</summary>
   public static void set_fade_in(JsonObject profile, string? name, int step)
   {
      if (string.IsNullOrEmpty(name))
      {
         edit_warp(profile, warp => warp.Remove(FADE_IN));
         return;
      }

      if (step is < 1 or > FieldProfile.FADE_FULL)
      {
         throw new DocumentError($"the slow fade-in's step: 1 to {FieldProfile.FADE_FULL}");
      }

      edit_warp(profile, warp => warp[FADE_IN] = new JsonObject
      {
         [FieldProfile.WHEN] = hook(FieldProfile.HOOK_IF, name), [FADE_IN_STEP] = (long)step,
      });
   }

   /// <summary>The hook on a warp a script or a slot starts, or null.</summary>
   public static string? warp_starting(JsonObject profile)
   {
      return warp(profile).text(STARTING) is string text ? hook_name(text) : null;
   }

   /// <summary>Sets that hook; null or empty: none.</summary>
   public static void set_warp_starting(JsonObject profile, string? name)
   {
      edit_warp(profile, warp => put(warp, STARTING,
                                     string.IsNullOrEmpty(name) ? null : hook(FieldProfile.hooks_of[STARTING], name)));
   }
}
