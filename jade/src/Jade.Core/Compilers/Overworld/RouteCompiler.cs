using System.Buffers.Binary;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Overworld;

/// <summary>A step of a route breaks a rule.</summary>
/// <param name="message">What is wrong with it.</param>
public sealed class RouteError(string message) : Exception(message);

/// <summary>What the steps of a route name.</summary>
/// <param name="flag">Gives a flag's number.</param>
/// <param name="sprite">Gives a sprite's asset key.</param>
/// <param name="step">Gives the number of a step the game declares, or null where there are none.</param>
public sealed record RouteNames(Func<string, int> flag, Func<string, uint> sprite, Func<string, int>? step = null);

/// <summary>Compiles an object's move route: steps such as "down 2", "wait 30" or "face toward" to bytes.</summary>
public static class RouteCompiler
{
   /// <summary>Options an object can have, as bits.</summary>
   public static readonly IReadOnlyDictionary<string, int> OPTIONS = new OrderedDictionary<string, int>
   {
      ["walk_anim"] = 1, ["step_anim"] = 2, ["direction_fix"] = 4, ["through"] = 8, ["on_top"] = 16,
   };

   /// <summary>Options of an object that sets none.</summary>
   public const int DEFAULT_OPTIONS = 1;

   /// <summary>Highest speed.</summary>
   public const int MAX_SPEED = 4;

   /// <summary>Highest frequency.</summary>
   public const int MAX_FREQUENCY = 5;

   private const int DEFAULT_SPEED = 2;
   private const int MAX_BYTES = 4096;
   private const int MAX_MOVES = 255;
   private const int MAX_JUMP = 8;
   private const int MAX_WAIT = 65535;
   private const int MAX_STEP_ARGUMENT = 255;
   private const int REPEATS = 1;
   private const int SKIPS = 2;

   /// <summary>The operations, in the engine's order.</summary>
   private enum Op : byte
   {
      End, Move, Random, Toward, Away, Forward, Backward, Jump, Wait, Face, TurnRight, TurnLeft, TurnAround,
      TurnRandom, FaceToward, FaceAway, Flag, Speed, Frequency, Option, Sprite, Visible, InPlace, FaceOriginal, Game,
   }

   private static readonly OrderedDictionary<string, Op> plain = new()
   {
      ["random"] = Op.Random, ["toward"] = Op.Toward, ["away"] = Op.Away, ["forward"] = Op.Forward,
      ["backward"] = Op.Backward,
   };

   private static readonly OrderedDictionary<string, Op> turns = new()
   {
      ["right"] = Op.TurnRight, ["left"] = Op.TurnLeft, ["around"] = Op.TurnAround, ["random"] = Op.TurnRandom,
   };

   private static readonly OrderedDictionary<string, Op> faces = new()
   {
      ["toward"] = Op.FaceToward, ["away"] = Op.FaceAway, ["original"] = Op.FaceOriginal,
   };

   /// <summary>Compiles the route of an object in a map file.</summary>
   /// <param name="steps">Its steps, each a text.</param>
   /// <param name="repeats">Whether it starts over at its end.</param>
   /// <param name="skips">Whether a blocked step is left out.</param>
   /// <param name="names">What its steps name.</param>
   /// <param name="where">What the route belongs to, for a refusal, or null.</param>
   /// <exception cref="ManifestError">A step breaks a rule.</exception>
   public static byte[] compile(IReadOnlyList<object?> steps, bool repeats, bool skips, RouteNames names,
                                string? where = null)
   {
      try
      {
         return compile(steps.Select(words).ToList(), repeats, skips, names);
      }
      catch (RouteError e)
      {
         throw new ManifestError($"{(where is null ? "" : $"{where}: ")}{e.Message}");
      }
   }

   /// <summary>Compiles a route.</summary>
   /// <param name="steps">The words of each step.</param>
   /// <param name="repeats">Whether it starts over at its end.</param>
   /// <param name="skips">Whether a blocked step is left out.</param>
   /// <param name="names">What its steps name.</param>
   /// <exception cref="RouteError">A step breaks a rule.</exception>
   public static byte[] compile(IReadOnlyList<IReadOnlyList<string>> steps, bool repeats, bool skips, RouteNames names)
   {
      List<byte> code = [(byte)((repeats ? REPEATS : 0) | (skips ? SKIPS : 0))];
      bool takes_time = false;

      for (int i = 0; i < steps.Count; i++)
      {
         try
         {
            byte[] step = compile([.. steps[i]], names);
            takes_time |= (Op)step[0] is (>= Op.Move and <= Op.Wait) or Op.InPlace;
            code.AddRange(step);
         }
         catch (RouteError e)
         {
            throw new RouteError($"step {i + 1} ({string.Join(' ', steps[i])}): {e.Message}");
         }
      }

      if (repeats && !takes_time)
      {
         throw new RouteError("a repeating route needs a step that takes time (a move, jump or wait)");
      }

      code.Add((byte)Op.End);
      return code.Count <= MAX_BYTES ? [.. code]
         : throw new RouteError($"route is {code.Count} bytes; at most {MAX_BYTES}");
   }

   /// <summary>The words of a step written as one text.</summary>
   /// <exception cref="RouteError">It is no text.</exception>
   public static IReadOnlyList<string> words(object? step)
   {
      return step is string text
         ? text.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)
         : throw new RouteError($"a step is a string, got {JsonText.repr(step)}");
   }

   private static byte[] compile(string[] words, RouteNames names)
   {
      if (words is not [string word, .. string[] rest])
      {
         throw new RouteError("empty step");
      }

      if (Rules.DIRECTIONS.Contains(word))
      {
         need(rest.Length <= 1, $"{word} takes at most a count");
         int count = rest is [string given] ? number(given, 1, MAX_MOVES, $"{word} count") : 1;
         return bytes(Op.Move, Rules.DIRECTIONS.position(word), count);
      }

      if (plain.TryGetValue(word, out Op op) || word is "show" or "hide")
      {
         need(rest.Length == 0, $"{word} takes nothing");
         return word is "show" or "hide" ? bytes(Op.Visible, word is "show" ? 1 : 0) : bytes(op);
      }

      if (OPTIONS.TryGetValue(word, out int option))
      {
         need(rest is ["on" or "off"], $"{word} takes on or off");
         return bytes(Op.Option, option, rest[0] is "on" ? 1 : 0);
      }

      switch (word)
      {
         case "jump":
            need(rest.Length == 2, "jump takes dx and dy");
            return bytes(Op.Jump, number(rest[0], -MAX_JUMP, MAX_JUMP, "jump dx"),
                         number(rest[1], -MAX_JUMP, MAX_JUMP, "jump dy"));

         case "wait":
            need(rest.Length == 1, "wait takes frames");
            return [(byte)Op.Wait, .. word_bytes(number(rest[0], 1, MAX_WAIT, "wait frames"))];

         case "face":
            need(rest.Length == 1 && (Rules.DIRECTIONS.Contains(rest[0]) || faces.ContainsKey(rest[0])),
                 $"face takes one of {string.Join(", ", Rules.DIRECTIONS.Concat(faces.Keys))}");
            return faces.TryGetValue(rest[0], out Op face) ? bytes(face)
                                                           : bytes(Op.Face, Rules.DIRECTIONS.position(rest[0]));

         case "turn":
            need(rest.Length == 1 && turns.ContainsKey(rest[0]), $"turn takes one of {string.Join(", ", turns.Keys)}");
            return bytes(turns[rest[0]]);

         case "set" or "clear":
            need(rest.Length == 1, $"{word} takes a flag name");
            return [(byte)Op.Flag, .. word_bytes(names.flag(rest[0])), (byte)(word is "set" ? 1 : 0)];

         case "speed":
            need(rest.Length == 1, "speed takes 1-4");
            return bytes(Op.Speed, number(rest[0], 1, MAX_SPEED, "speed"));

         case "frequency":
            need(rest.Length == 1, "frequency takes 1-5");
            return bytes(Op.Frequency, number(rest[0], 1, MAX_FREQUENCY, "frequency"));

         case "sprite":
            need(rest.Length == 1 && rest[0].StartsWith(Rules.SPRITE, StringComparison.Ordinal), "sprite takes sprite:NAME");
            byte[] key = new byte[sizeof(uint)];
            BinaryPrimitives.WriteUInt32LittleEndian(key, names.sprite(rest[0]));
            return [(byte)Op.Sprite, .. key];

         case "in_place":
            need(rest.Length is 1 or 2 && Rules.DIRECTIONS.Contains(rest[0]),
                 "in_place takes a direction and a speed (1-4)");
            return bytes(Op.InPlace, Rules.DIRECTIONS.position(rest[0]),
                         rest.Length == 2 ? number(rest[1], 1, MAX_SPEED, "in_place speed") : DEFAULT_SPEED);

         case "step":
            need(rest.Length is 1 or 2, "step takes a game route step's name and an optional argument");
            need(names.step is not null, "game route steps need the scripts' step declarations");
            int argument = rest.Length == 2 ? number(rest[1], 0, MAX_STEP_ARGUMENT, "step argument") : 0;
            return bytes(Op.Game, names.step!(rest[0]), argument);

         default:
            throw new RouteError($"unknown step {JsonText.repr(word)}");
      }
   }

   private static void need(bool holds, string message)
   {
      if (!holds)
      {
         throw new RouteError(message);
      }
   }

   private static int number(string word, int lowest, int highest, string what)
   {
      if (PythonText.parse_integer(word) is not { } value)
      {
         throw new RouteError($"{what} must be a number, got {JsonText.repr(word)}");
      }

      return value >= lowest && value <= highest
         ? (int)value
         : throw new RouteError($"{what} must be {lowest}-{highest}, got {value}");
   }

   private static byte[] bytes(Op op, params int[] values) => [(byte)op, .. values.Select(v => unchecked((byte)v))];

   private static byte[] word_bytes(int value) => [(byte)value, (byte)(value >> 8)];
}
