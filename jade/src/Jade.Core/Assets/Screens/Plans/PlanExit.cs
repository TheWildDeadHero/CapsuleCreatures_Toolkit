using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>How a screen leaves.</summary>
/// <param name="call">The engine's function.</param>
/// <param name="next">The plan of the screen that takes its place, or "".</param>
public sealed record PlanExit(string call, string next)
{
   /// <summary>Plays the out fade, then leaves.</summary>
   public const string CLOSE = "close";

   private const string CLOSE_NOW = "close_now";
   private const string REPLACE = "replace";
   private const string REPLACE_NOW = "replace_now";
   private const string BELOW = "what is below";

   private static readonly string[] keys = ["call", "next"];

   /// <summary>The functions that leave a screen.</summary>
   public static IReadOnlyList<string> CALLS { get; } = [CLOSE, CLOSE_NOW, REPLACE, REPLACE_NOW];

   /// <summary>Whether another screen takes its place.</summary>
   public bool is_replacing => call is REPLACE or REPLACE_NOW;

   /// <summary>Whether it leaves without its out fade.</summary>
   public bool is_unfaded => call is CLOSE_NOW or REPLACE_NOW;

   /// <summary>Refuses an exit the engine does not have.</summary>
   public static void check(object? value)
   {
      if (value is not JsonObject given || given.Keys.Except(keys).Any())
      {
         throw new DocumentError($"an exit is {{{string.Join(", ", keys)}}}");
      }

      object? call = given.get("call", CLOSE);

      if (call is not string name || !CALLS.Contains(name))
      {
         throw new DocumentError($"exit call {JsonText.repr(call)}: one of {string.Join(", ", CALLS)}");
      }

      if (!PlanWords.has_exit(name))
      {
         throw new DocumentError($"the engine's screen.h has no {name}() (it came with a newer engine)");
      }

      if (given.get("next") is not (null or "") and var next && !PlanFields.is_name(next))
      {
         throw new DocumentError($"exit next {JsonText.repr(next)}: a plan's snake_case name");
      }
   }

   /// <summary>What happens in which frame after the call.</summary>
   /// <param name="fade_calls">Calls the out fade takes.</param>
   public List<(int frame, string text)> frames(int fade_calls)
   {
      string shown = next.Length > 0 ? next : "the next screen";
      string then = is_replacing ? $"{shown}'s setup makes its first call (what is below stays given up)"
         : $"{BELOW} resumes (a screen's setup again with resumed = true, or the field's Host::resume steps)";

      if (is_unfaded)
      {
         return [(0, $"{call}(): no out fade; the frame's other steps run, the screen leaves at its end"), (1, then)];
      }

      List<(int, string)> made =
      [
         (0, fade_calls > 0 ? $"{call}(): the out fade's first call ({fade_calls} calls, one a frame)"
             : $"{call}(): no out fade (out is none)"),
      ];

      if (fade_calls > 1)
      {
         made.Add((fade_calls - 1, "the out fade's last call"));
      }

      int leaves = Math.Max(1, fade_calls);
      made.Add((leaves, "the screen leaves (Screen::leave(false)); nothing else runs"));
      made.Add((leaves + 1, then));
      return made;
   }
}
