using System.Numerics;
using System.Text;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Animation;

/// <summary>A command of an affine animation as the engine stores it.</summary>
/// <param name="a">The x scale's change, or the command's type.</param>
/// <param name="b">The y scale's change, or the command's number.</param>
/// <param name="c">The turn, in 256ths.</param>
/// <param name="d">The frames.</param>
public readonly record struct AffineCommand(int a, int b, int c, int d)
{
   /// <summary><see cref="a"/> of a loop.</summary>
   public const int LOOP = 0x7FFD;

   /// <summary><see cref="a"/> of a jump.</summary>
   public const int JUMP = 0x7FFE;

   /// <summary><see cref="a"/> of the end.</summary>
   public const int END = 0x7FFF;
}

/// <summary>Files of affine animations (capsule.affine-anims/1): how sprites scale and turn.</summary>
public static partial class AffineAnimations
{
   /// <summary>The schema of the files.</summary>
   public const string SCHEMA = "capsule.affine-anims/1";

   /// <summary>How the files' names end.</summary>
   public const string FILE_ENDING = ".affine.json";

   /// <summary>The kinds of commands.</summary>
   public static readonly IReadOnlyList<string> KINDS = ["frame", "loop", "jump", "end"];

   private const string SPACE = "af";
   private const int LINE_LENGTH = 120;
   private const string INDENT = "   ";

   /// <summary>The fields of each kind of command.</summary>
   public static IReadOnlyList<string> fields_of(string? kind)
   {
      return kind switch
      {
         "frame" => ["x_scale", "y_scale", "rotation", "duration"],
         "loop" => ["count"],
         "jump" => ["target"],
         _ => [],
      };
   }

   /// <summary>A new command of a kind, everything 0.</summary>
   public static JsonObject new_command(string kind)
   {
      JsonObject made = new() { ["op"] = kind };

      foreach (string field in fields_of(kind))
      {
         made[field] = 0L;
      }

      return made;
   }

   /// <summary>A new file's content: three animations to start from.</summary>
   public static JsonObject sample()
   {
      const int ONE = AffineMath.SCALE_ONE;
      return new JsonObject
      {
         ["schema"] = SCHEMA,
         ["anims"] = new JsonArray(
         [
            animation("spin", frame(0, 0, 4, 1), with("jump", 0)),
            animation("pulse", frame(ONE, ONE), with("loop", 0), frame(16, 16, 0, 8), frame(-16, -16, 0, 8),
                      with("loop", 3), new_command("end")),
            animation("squash", frame(ONE, ONE), frame(-8, 8, 0, 12), frame(8, -8, 0, 12), with("jump", 1)),
         ]),
      };

      static JsonObject animation(string name, params JsonObject[] commands)
      {
         return new JsonObject { ["name"] = name, ["cmds"] = new JsonArray(commands) };
      }

      static JsonObject frame(long x, long y, long turn = 0, long frames = 0)
      {
         return new JsonObject
         {
            ["op"] = "frame", ["x_scale"] = x, ["y_scale"] = y, ["rotation"] = turn, ["duration"] = frames,
         };
      }

      static JsonObject with(string kind, long value)
      {
         JsonObject made = new_command(kind);
         made[fields_of(kind)[0]] = value;
         return made;
      }
   }

   /// <summary>A command as the engine stores it.</summary>
   /// <exception cref="DocumentError">A value does not fit.</exception>
   public static AffineCommand compile(object? value)
   {
      JsonObject entry = value as JsonObject ?? throw new DocumentError("a command is an object");
      string? kind = entry.text("op");

      switch (kind)
      {
         case "frame":
            int x = field(entry, "x_scale", short.MinValue, short.MaxValue);
            int y = field(entry, "y_scale", short.MinValue, short.MaxValue);
            int turn = field(entry, "rotation", sbyte.MinValue, sbyte.MaxValue);
            int frames = field(entry, "duration", 0, byte.MaxValue);
            return x is AffineCommand.LOOP or AffineCommand.JUMP or AffineCommand.END
               ? throw new DocumentError($"frame x_scale 0x{x:x} is a command type value")
               : new AffineCommand(x, y, (byte)turn, frames);

         case "loop":
            return new AffineCommand(AffineCommand.LOOP, field(entry, "count", 0, byte.MaxValue), 0, 0);

         case "jump":
            return new AffineCommand(AffineCommand.JUMP, field(entry, "target", 0, byte.MaxValue), 0, 0);

         case "end":
            return new AffineCommand(AffineCommand.END, 0, 0, 0);

         default:
            throw new DocumentError(
               $"unknown command {JsonText.repr(entry.get("op"))} (one of {string.Join(", ", KINDS)})");
      }
   }

   /// <summary>What is wrong with a file's content.</summary>
   public static List<string> check(JsonObject data)
   {
      List<string> found = [];

      if (data.text("schema") != SCHEMA)
      {
         found.Add($"schema is {JsonText.repr(data.get("schema"))}, not {JsonText.repr(SCHEMA)}");
      }

      if (data.array("anims") is not JsonArray animations)
      {
         return [.. found, "'anims' is not a list"];
      }

      HashSet<string> names = [];

      for (int i = 0; i < animations.Count; i++)
      {
         JsonObject? animation = animations[i] as JsonObject;
         object? name = animation?.get("name");

         if (name is not string text || !identifier().IsMatch(text))
         {
            found.Add($"animation {i}: name {JsonText.repr(name)} is not an identifier");
         }
         else if (names.Contains(text))
         {
            found.Add($"animation {i}: name {JsonText.repr(name)} is used twice");
         }

         names.Add(PythonValues.text_of(name));
         found.AddRange(check_commands(PythonValues.text_of(name), animation?.array("cmds")));
      }

      return found;
   }

   /// <summary>The animations as a C++ header.</summary>
   /// <param name="data">A file's content.</param>
   /// <param name="source">The file's name for a remark, or "".</param>
   /// <exception cref="DocumentError">The content has mistakes.</exception>
   public static string export(JsonObject data, string source = "")
   {
      List<string> problems = check(data);

      if (problems.Count > 0)
      {
         throw new DocumentError(string.Join("; ", problems));
      }

      List<string> lines =
      [
         "// Generated by the Studio's affine animation editor" + (source.Length > 0 ? $" from {source}" : "") +
         ": do not edit.",
         $"// Include it where `namespace {SPACE} = capsule::screen::affine;` is in scope.", "#pragma once", "",
      ];

      foreach (JsonObject animation in data.array("anims")!.objects())
      {
         string name = animation.text("name")!;
         string symbol = symbol_of(name);
         List<string> commands = animation.array("cmds")!.objects().Select(source_of).ToList();
         string head = $"inline constexpr {SPACE}::Cmd {symbol}[] = {{";
         string line = head + string.Join(", ", commands) + "};";
         lines.Add($"/// Affine animation {name} ({commands.Count} commands).");
         lines.AddRange(line.Length <= LINE_LENGTH ? [line]
                           : [head, .. commands.Select(command => $"{INDENT}{command},"), "};"]);
         lines.AddRange("/// Its table (a sprite template's affine animations).",
                        $"inline constexpr const {SPACE}::Cmd* {symbol}Table[] = {{{symbol}}};", "");
      }

      return string.Join('\n', lines);
   }

   /// <summary>Writes a text file unless it holds the text already.</summary>
   /// <returns>Whether it was written.</returns>
   public static bool write_if_changed(string path, string text)
   {
      byte[] data = Encoding.UTF8.GetBytes(text.Replace("\r\n", "\n"));

      if (File.Exists(path) && File.ReadAllBytes(path).AsSpan().SequenceEqual(data))
      {
         return false;
      }

      Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
      File.WriteAllBytes(path, data);
      return true;
   }

   private static List<string> check_commands(string name, JsonArray? commands)
   {
      if (commands is not { Count: > 0 })
      {
         return [$"{name}: no commands"];
      }

      List<string> found = [];

      for (int i = 0; i < commands.Count; i++)
      {
         try
         {
            AffineCommand command = compile(commands[i]);

            if (command.a == AffineCommand.JUMP && command.b >= commands.Count)
            {
               object? target = ((JsonObject)commands[i]!).get("target");
               found.Add($"{name} command {i}: jump to {PythonValues.text_of(target)}, past the last command");
            }
         }
         catch (DocumentError e)
         {
            found.Add($"{name} command {i}: {e.Message}");
         }
      }

      object? last = (commands[^1] as JsonObject)?.get("op");

      if (last is not ("end" or "jump"))
      {
         found.Add($"{name}: the last command is {JsonText.repr(last)}: an animation ends with end or jump");
      }

      return found;
   }

   private static int field(JsonObject entry, string name, int lowest, int highest)
   {
      string kind = entry.text("op")!;
      BigInteger value;

      try
      {
         value = PythonValues.whole(entry.get(name, 0L));
      }
      catch (ManifestError e)
      {
         throw new DocumentError($"{kind}: {e.Message}");
      }

      return value >= lowest && value <= highest ? (int)value
         : throw new DocumentError($"{kind} {name} {value} is outside {lowest} to {highest}");
   }

   private static string source_of(JsonObject command)
   {
      string kind = command.text("op")!;
      return $"{SPACE}::{kind}(" +
             string.Join(", ", fields_of(kind).Select(f => PythonValues.whole(command.get(f, 0L)))) + ")";
   }

   private static string symbol_of(string name)
   {
      return "k" + string.Concat(name.Split('_', StringSplitOptions.RemoveEmptyEntries)
                                     .Select(part => char.ToUpperInvariant(part[0]) + part[1..])) + "Affine";
   }

   [GeneratedRegex(@"^[A-Za-z_][A-Za-z0-9_]*\z")]
   private static partial Regex identifier();
}
