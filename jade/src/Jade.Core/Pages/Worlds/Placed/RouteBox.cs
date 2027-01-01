using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>A move route written as text: checked while it is typed, stored by a button.</summary>
/// <param name="key">Tells two boxes of a form apart.</param>
/// <param name="refresh">Shows the form again.</param>
/// <param name="apply">Stores the steps: the text, whether it repeats, whether it skips blocked steps.</param>
internal sealed class RouteBox(string key, Action refresh, Action<string, bool, bool> apply)
{
   private const int LINES = 5;

   private const string STEP_TIP =
      """
      Steps, one per line:
      up | down | left | right [n]     n cells (1-255, default 1)
      random | toward | away           one step: at random, towards / away from the player
      forward | backward               one step the way it faces / backwards (facing kept)
      jump dx dy                       to a cell up to 8 away (jump 0 0: in place)
      wait n                           n frames (1-65535)
      face up | down | left | right | toward | away
      face original                    back to the facing of its page (map objects)
      turn right | left | around | random
      set FLAG | clear FLAG            a flag of the scripts manifest
      speed n                          1-4 (2 = walking)
      frequency n                      1-5 (3 = default; 5 = its own movement acts at once)
      walk_anim | step_anim | direction_fix | through | on_top  on | off
      sprite sprite:NAME               changes the sprite (an asset key)
      show | hide
      in_place up | down | left | right [speed]   one step's time walking in place facing there (speed 1-4)
      step NAME [arg]                  a game route step (`step NAME;` declarations of the scripts; arg 0-255)
      """;

   private string shown = "";
   private string text = "";
   private bool repeats = true;
   private bool skips;

   /// <summary>The box.</summary>
   /// <param name="route">The route stored, or null.</param>
   /// <param name="owner">What it belongs to: a draft is kept while neither this nor the route changes.</param>
   /// <param name="flags">The flags it can name, or null for any.</param>
   /// <param name="is_open">Whether it can be edited.</param>
   public Column view(JsonObject? route, string owner, IReadOnlyList<string>? flags, bool is_open)
   {
      string stored = $"{owner}|{(route is null ? "" : JsonText.repr(route))}";

      if (stored != shown)
      {
         shown = stored;
         text = string.Join('\n', route?.array("steps")?.OfType<string>() ?? []);
         repeats = route?.get("repeat", true) is not false;
         skips = route?.get("skip") is true;
      }

      string? error = is_open ? ObjectEdits.route_error(ObjectEdits.route_steps(text), repeats, skips, flags) : null;
      return new Column(
         new TextField(null, text, typed =>
         {
            text = typed;
            refresh();
         })
         {
            key = $"{key} text", lines = LINES, live = true, mono = true, read_only = !is_open, tip = STEP_TIP,
            placeholder = "one step per line, e.g.\nleft 2\nwait 30\nright 2",
         },
         new Row(new Check("repeat", repeats, on =>
                 {
                    repeats = on;
                    refresh();
                 })
                 {
                    key = $"{key} repeat", enabled = is_open,
                 },
                 new Check("skip blocked", skips, on =>
                 {
                    skips = on;
                    refresh();
                 })
                 {
                    key = $"{key} skip", enabled = is_open,
                 },
                 new Button("Apply route", () => apply(text, repeats, skips))
                 {
                    key = $"{key} apply", enabled = is_open, tip = "Store the steps (one undo step)",
                 }),
         !is_open ? null
         : error is null ? new Label("The steps compile.", TextStyle.Muted) { key = $"{key} status" }
         : new Label($"error: {error}", TextStyle.Error) { key = $"{key} status" });
   }
}
