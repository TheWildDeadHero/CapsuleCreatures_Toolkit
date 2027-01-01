using System.Text.RegularExpressions;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;

namespace Jade.Core.Assets.Animation;

/// <summary>A scene of the engine's animation sandbox.</summary>
/// <param name="index">Its number.</param>
/// <param name="name">Its name.</param>
/// <param name="first">Its first frame, from 1.</param>
/// <param name="frames">Its frames.</param>
public sealed record AnimScene(int index, string name, int first, int frames);

/// <summary>The viewer failed; the message says how.</summary>
public sealed class ViewerError(string message) : Exception(message);

/// <summary>Shows frames of the engine's animation sandbox, which its viewer program draws.</summary>
public sealed partial class SceneViewer
{
   /// <summary>The variable that names the program.</summary>
   public const string VARIABLE = "CAPSULE_ANIM_VIEW";

   /// <summary>The program's name.</summary>
   public const string PROGRAM = "capsule_anim_view";

   private const string SCENES = "apps/sandbox_anim/src/scenes.h";
   private const string BUILD_FOLDERS = "build*";
   private const int BUILD_DEPTH = 2;
   private const int DEFAULT_SCENES = 4;
   private const int DEFAULT_FRAMES = 180;
   private const int MOST_FRAMES = 256;
   private const int READ_AHEAD = 60;
   private const int FRAME_BYTES = ScreenPicture.WIDTH * ScreenPicture.HEIGHT * sizeof(ushort);
   private const int BYTE_BITS = 8;

   private static readonly TimeSpan patience = TimeSpan.FromSeconds(60);

   private readonly Dictionary<int, byte[]> frames = [];

   /// <summary>Uses a program.</summary>
   /// <exception cref="ViewerError">There is none.</exception>
   public SceneViewer(string program)
   {
      this.program = program;

      if (!File.Exists(program))
      {
         throw new ViewerError($"{Path.GetFileName(program)}: no such program");
      }
   }

   /// <summary>The program's file.</summary>
   public string program { get; }

   /// <summary>The scenes, as the engine's sandbox names them.</summary>
   public static List<AnimScene> scenes()
   {
      string? header = EngineFolder.path is string engine ? Path.Combine(engine, SCENES) : null;
      string text = header is not null && File.Exists(header) ? File.ReadAllText(header) : "";
      int count = constant(text, "kScenes", DEFAULT_SCENES);
      int each = constant(text, "kSceneFrames", DEFAULT_FRAMES);
      Dictionary<int, string> names = [];

      // The header's remark names them: "0 affine (...), 1 scanline (...".
      foreach (Match match in scene_name().Matches(text))
      {
         names[int.Parse(match.Groups["number"].Value)] = match.Groups["name"].Value;
      }

      return Enumerable.Range(0, count)
                       .Select(i => new AnimScene(i, names.GetValueOrDefault(i, $"scene {i}"), i * each + 1,
                                                  each)).ToList();
   }

   /// <summary>Looks for the program: the variable's, then the engine's build folders.</summary>
   public static string? find()
   {
      List<string> candidates = [];

      if (Environment.GetEnvironmentVariable(VARIABLE) is { Length: > 0 } named)
      {
         candidates.Add(named);
      }

      if (EngineFolder.path is string engine)
      {
         EnumerationOptions deep = new() { RecurseSubdirectories = true, MaxRecursionDepth = BUILD_DEPTH };
         candidates.AddRange(Directory.GetDirectories(engine, BUILD_FOLDERS).Order(StringComparer.Ordinal).SelectMany(
            build => Directory.GetFiles(build, PROGRAM + "*", deep)
                              .Where(file => Path.GetFileNameWithoutExtension(file) == PROGRAM)
                              .OrderBy(file => file.Count(c => c == Path.DirectorySeparatorChar))
                              .ThenBy(file => file, StringComparer.Ordinal)));
      }

      return candidates.FirstOrDefault(is_program);
   }

   /// <summary>A frame's picture. A frame that is not read yet starts the program, which gives the next ones too.
   /// </summary>
   /// <exception cref="ViewerError">The program failed.</exception>
   public PixelImage frame(int number)
   {
      if (!has(number))
      {
         read(Enumerable.Range(number, READ_AHEAD));
      }

      byte[] raw = frames[number];
      PixelImage image = new(ScreenPicture.WIDTH, ScreenPicture.HEIGHT);

      for (int i = 0; i < image.count; i++)
      {
         int at = i * sizeof(ushort);
         image.set(i, Color5.from_bgr555(raw[at] | raw[at + 1] << BYTE_BITS).expanded());
      }

      return image;
   }

   /// <summary>Whether a frame is read already.</summary>
   public bool has(int number) => frames.ContainsKey(number);

   /// <summary>Reads frames that are not read yet.</summary>
   /// <exception cref="ViewerError">The program failed.</exception>
   public void read(IEnumerable<int> numbers)
   {
      foreach (int[] wanted in numbers.Where(n => n >= 1 && !has(n)).Distinct().Order().Chunk(MOST_FRAMES))
      {
         byte[] raw = run_frames(wanted);

         if (raw.Length != FRAME_BYTES * wanted.Length)
         {
            throw new ViewerError(
               $"the viewer wrote {raw.Length} bytes for {wanted.Length} frames ({FRAME_BYTES} each)");
         }

         for (int i = 0; i < wanted.Length; i++)
         {
            frames[wanted[i]] = raw[(i * FRAME_BYTES)..((i + 1) * FRAME_BYTES)];
         }
      }
   }

   /// <summary>Runs the program's own check of the scenes.</summary>
   /// <returns>Whether it passed, and its report.</returns>
   /// <exception cref="ViewerError">The program failed to run.</exception>
   public (bool is_passed, string report) check()
   {
      (int status, string text) = run("--check");
      return (status == 0, text);
   }

   private byte[] run_frames(int[] wanted)
   {
      string folder = Directory.CreateTempSubdirectory("capsule_anim_view_").FullName;

      try
      {
         string file = Path.Combine(folder, "frames.raw");
         (int status, string text) = run("--frames", string.Join(',', wanted), "--out", file);
         return status == 0 && File.Exists(file) ? File.ReadAllBytes(file)
            : throw new ViewerError($"{Path.GetFileName(program)} failed ({status}): {text}");
      }
      finally
      {
         Directory.Delete(folder, true);
      }
   }

   private (int status, string text) run(params string[] arguments)
   {
      string name = Path.GetFileName(program);

      try
      {
         ProgramRun ran = Programs.run([program, .. arguments], patience);
         return (ran.exit_code, (ran.output + ran.errors).Trim());
      }
      catch (ProgramTimeoutError)
      {
         throw new ViewerError($"{name}: it did not end within {patience.TotalSeconds} seconds");
      }
      catch (DocumentError e)
      {
         throw new ViewerError(e.Message);
      }
   }

   private static bool is_program(string file)
   {
      const UnixFileMode RUNS = UnixFileMode.UserExecute | UnixFileMode.GroupExecute | UnixFileMode.OtherExecute;
      return File.Exists(file) && (OperatingSystem.IsWindows() || (File.GetUnixFileMode(file) & RUNS) != 0);
   }

   private static int constant(string text, string name, int missing)
   {
      Match match = Regex.Match(text, $@"\b{name}\s*=\s*(\d+)\s*;");
      return match.Success ? int.Parse(match.Groups[1].Value) : missing;
   }

   [GeneratedRegex(@"\b(?<number>\d+) (?<name>[a-z]+) \(")]
   private static partial Regex scene_name();
}
