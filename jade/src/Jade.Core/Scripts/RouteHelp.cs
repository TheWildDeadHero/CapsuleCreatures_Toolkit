using System.Text.RegularExpressions;
using Jade.Core.Engine;

namespace Jade.Core.Scripts;

/// <summary>What the editor knows of the steps of move routes: their words, and what each does.</summary>
internal static partial class RouteHelp
{
   private const string HEADER = "include/capsule/script/route.h";

   /// <summary>The steps, one line for those that belong together: how they are written, then what they do.</summary>
   private static readonly string[] table =
   [
      "up | down | left | right [n]     n cells (1-255, default 1)",
      "random | toward | away           one step: at random, towards / away from the player",
      "forward | backward               one step the way it faces / backwards (facing kept)",
      "jump dx dy                       to a cell up to 8 away (jump 0 0: in place)",
      "wait n                           n frames (1-65535)",
      "face up | down | left | right | toward | away",
      "turn right | left | around | random",
      "set FLAG | clear FLAG            a flag of the scripts manifest",
      "speed n                          1-4 (2 = walking)",
      "frequency n                      1-5 (3 = default)",
      "walk_anim | step_anim | direction_fix | through | on_top  on | off",
      "sprite sprite:NAME",
      "show | hide",
      "in_place up | down | left | right [speed]   one step's time walking in place facing there (speed 1-4)",
      "face original                    back to the facing of its page (map objects)",
      "step NAME [arg]                  a game route step (`step NAME;` declarations of the scripts; arg 0-255)",
   ];

   private static readonly string[] switches = ["on", "off"];

   /// <summary>The words of the steps, with the words each may be followed by.</summary>
   public static readonly IReadOnlyDictionary<string, IReadOnlyList<string>> STEPS =
      new OrderedDictionary<string, IReadOnlyList<string>>
      {
         ["up"] = [], ["down"] = [], ["left"] = [], ["right"] = [], ["random"] = [], ["toward"] = [], ["away"] = [],
         ["forward"] = [], ["backward"] = [], ["jump"] = [], ["wait"] = [],
         ["face"] = ["up", "down", "left", "right", "toward", "away", "original"],
         ["turn"] = ["right", "left", "around", "random"], ["set"] = [], ["clear"] = [], ["speed"] = [],
         ["frequency"] = [], ["walk_anim"] = switches, ["step_anim"] = switches, ["direction_fix"] = switches,
         ["through"] = switches, ["on_top"] = switches, ["sprite"] = [], ["show"] = [], ["hide"] = [],
         ["in_place"] = ["up", "down", "left", "right"], ["step"] = [],
      };

   /// <summary>What a step does, or null for a word that is none.</summary>
   /// <param name="word">The step's word.</param>
   public static string? of(string word)
   {
      if (!STEPS.ContainsKey(word))
      {
         return null;
      }

      List<string> lines = table.Where(line => words_of(line).Contains(word)).ToList();
      lines.AddRange(run_time_lines(word));

      if (word == "in_place")
      {
         lines.Add("the mover walks in place: its walk animation plays for the step's time");
      }

      return lines.Count > 0 ? string.Join('\n', lines) : null;
   }

   private static IEnumerable<string> words_of(string line)
   {
      string syntax = gap().Split(line)[0];
      return syntax.Split('|').Select(part => part.Trim().Split(' ')[0]);
   }

   private static IEnumerable<string> run_time_lines(string word)
   {
      string path = Path.Combine(EngineFolder.path ?? "", HEADER);

      if (EngineFolder.path is null || !File.Exists(path))
      {
         return [];
      }

      return File.ReadLines(path).Select(line => row().Match(line.Trim())).Where(match => match.Success)
                 .SelectMany(match => match.Groups["ops"].Value.Split('/')
                              .Where(op => snake_case(op.Trim()) == word)
                              .Select(_ => $"runs: {milestone().Replace(match.Groups["does"].Value, "")}"));
   }

   private static string snake_case(string name) => hump().Replace(name, "_").ToLowerInvariant();

   [GeneratedRegex(@"\s{2,}")]
   private static partial Regex gap();

   /// <summary>A row of the header's table of steps: the steps, their arguments, what they do.</summary>
   [GeneratedRegex(@"^///\s*\|\s*(?<ops>[^|]+?)\s*\|\s*(?<args>[^|]*?)\s*\|\s*(?<does>[^|]+?)\s*\|\s*$")]
   private static partial Regex row();

   [GeneratedRegex("(?<=[a-z])(?=[A-Z])")]
   private static partial Regex hump();

   /// <summary>The engine's notes on when it got something, which say nothing to the user.</summary>
   [GeneratedRegex(@"\b[A-Z]\d+: ")]
   private static partial Regex milestone();
}
