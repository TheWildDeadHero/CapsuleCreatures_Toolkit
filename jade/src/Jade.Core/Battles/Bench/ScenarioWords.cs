using System.Globalization;
using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Battles.Bench;

/// <summary>The keys and words of a bench scenario.</summary>
internal static partial class ScenarioWords
{
   public const string FORMAT = "format";
   public const string SEED = "seed";
   public const string NO_ESCAPE = "no_escape";
   public const string OWNER_TEXTS = "owner_texts";
   public const string FIELD = "field";
   public const string WEATHER = "weather";
   public const string WEATHER_TURNS = "weather_turns";
   public const string PARTIES = "parties";
   public const string MEMBERS = "members";
   public const string PARTY_DATA = "data";
   public const string POKES = "pokes";
   public const string CHOICES = "choices";
   public const string ANSWERS = "answers";
   public const string STOP = "stop";
   public const string TRACE = "trace";
   public const string EXPECT = "expect";
   public const string GENERATOR = "rng";
   public const string FIRST_MOVE = "first";
   public const string RUN_AWAY = "run";
   public const string MOVE = "move";
   public const string SWITCH = "switch";
   public const string TARGET = "target";
   public const string ITEM = "item";
   public const string EVENTS = "events";
   public const string UNOWNED = "unowned";

   /// <summary>The engine's own random generator.</summary>
   public const string DEFAULT_GENERATOR = "default";

   /// <summary>The seed of a new scenario.</summary>
   public const long DEFAULT_SEED = 1;

   /// <summary>The stop that waits for the battle's end.</summary>
   public const string STOP_END = "end";

   /// <summary>Who plays a party without a word about it.</summary>
   public const string DEFAULT_CONTROLLER = "ai";

   /// <summary>Who plays the player's party.</summary>
   public const string PLAYER_CONTROLLER = "human";

   /// <summary>The most parties of a battle.</summary>
   public const int MAX_PARTIES = 6;

   /// <summary>What a run can record.</summary>
   public static readonly IReadOnlyList<string> TRACES = [GENERATOR, "vm", EVENTS];

   /// <summary>Who can play a party.</summary>
   public static readonly IReadOnlyList<string> CONTROLLERS = [DEFAULT_CONTROLLER, PLAYER_CONTROLLER];

   /// <summary>The flags of a party.</summary>
   public static readonly IReadOnlyList<string> PARTY_FLAGS = [NO_ESCAPE, UNOWNED];

   /// <summary>What effects can ask for.</summary>
   public static readonly IReadOnlyList<string> ANSWER_KINDS = ["choice", "learn_move", "switch_target"];

   /// <summary>When a run stops.</summary>
   public static readonly IReadOnlyList<string> STOP_KINDS = [STOP_END, "turns", "steps"];

   /// <summary>The traces a scenario asks for.</summary>
   public static List<string> traces(JsonObject scenario)
   {
      return TRACES.Where(one => scenario.child(TRACE)?.get(one) is true).ToList();
   }

   /// <summary>The generator a scenario's expected transcript was made with.</summary>
   public static string generator(JsonObject scenario)
   {
      return scenario.text(GENERATOR) is string name && Compilers.Battles.Checks.is_identifier(name)
         ? name : DEFAULT_GENERATOR;
   }

   /// <summary>A typed whole number, or null.</summary>
   public static object? number(string text)
   {
      return !whole_number().IsMatch(text) ? null
         : JsonText.parse(BigInteger.Parse(text.Replace("_", ""), CultureInfo.InvariantCulture)
                                    .ToString(CultureInfo.InvariantCulture));
   }

   [GeneratedRegex(@"^\s*[+-]?[0-9]+(_[0-9]+)*\s*\z")]
   private static partial Regex whole_number();
}
