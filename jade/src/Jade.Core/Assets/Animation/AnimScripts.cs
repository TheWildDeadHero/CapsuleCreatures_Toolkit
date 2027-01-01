using System.Text;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Animation;
using Jade.Core.Documents;
using Jade.Core.Engine;

namespace Jade.Core.Assets.Animation;

/// <summary>How long the visuals of a symbol live. The game's code decides that; the user tells the editor.</summary>
/// <param name="frames">Frames, when no argument says it.</param>
/// <param name="from_arg">The argument that holds the frames, or null.</param>
/// <param name="offset">Added to the argument.</param>
public sealed record AnimLifetime(int frames = AnimLifetime.DEFAULT, int? from_arg = null, int offset = 0)
{
   /// <summary>Frames when nothing is said.</summary>
   public const int DEFAULT = 30;

   /// <summary>The frames of a visual made with some arguments.</summary>
   public int frames_for(IReadOnlyList<int> args)
   {
      return Math.Max(1, from_arg is int arg && arg >= 0 && arg < args.Count ? args[arg] + offset : frames);
   }
}

/// <summary>Reads banks of animation scripts for the editor.</summary>
public static class AnimScripts
{
   /// <summary>The rows of a timeline.</summary>
   public static readonly IReadOnlyList<string> LANES = ["sprites", "tasks", "sound", "bg", "control", "game"];

   /// <summary>The kinds of symbols that make something: a sprite, a visual task, a sound task.</summary>
   public static readonly IReadOnlyList<string> VISUAL_KINDS = ["sprite", "visual task", "sound task"];

   /// <summary>The lifetimes of the engine sandbox's visuals.</summary>
   public static readonly IReadOnlyDictionary<string, AnimLifetime> SAMPLE_LIFETIMES =
      new Dictionary<string, AnimLifetime>
      {
         ["ball"] = new(from_arg: 2, offset: -1), ["ghost"] = new(from_arg: 2, offset: -1),
         ["orbit"] = new(from_arg: 2, offset: -1), ["flash"] = new(66),
      };

   private const string TEXT_ENDING = ".canim";
   private const string SAMPLE = "apps/sandbox_anim/data/shapes.canim";

   /// <summary>The bank of the engine's sandbox.</summary>
   /// <exception cref="DocumentError">There is no engine.</exception>
   public static string sample => Path.Combine(EngineFolder.required, SAMPLE);

   /// <summary>The lane of a command.</summary>
   public static string lane_of(AnimCommand command)
   {
      return command.name switch
      {
         "create_sprite" => "sprites",
         "create_task" => "tasks",
         "create_sound_task" or "play_se" or "wait_sound" => "sound",
         "load_gfx" or "unload_gfx" or "set_blend" or "blend_off" or "bg_show" or "bg_scroll" => "bg",
         _ => command.op >= AnimBank.FIRST_GAME_OPCODE ? "game" : "control",
      };
   }

   /// <summary>Opens a bank, or the text of one.</summary>
   /// <exception cref="ManifestError">It can't be read.</exception>
   public static AnimBank load(string path)
   {
      try
      {
         byte[] data = File.ReadAllBytes(path);
         return AnimBank.read(Path.GetExtension(path).Equals(TEXT_ENDING, StringComparison.OrdinalIgnoreCase)
                                 ? AnimAssembler.assemble(new UTF8Encoding(false, true).GetString(data)) : data);
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException or ArgumentException)
      {
         string reason = e is ManifestError ? e.Message : FileProblems.reason(e, path);
         throw new ManifestError($"{Path.GetFileName(path)}: {reason}");
      }
   }

   /// <summary>A command's operands as text.</summary>
   public static string text_of(AnimBank bank, AnimCommand command)
   {
      return string.Join(' ', command.signature.Zip(command.operands, (letter, operand) =>
         letter == AnimBank.ADDRESS ? $"@{address_text(operand.value)}"
            : AnimAssembler.operand_text(bank, letter, operand)));
   }

   /// <summary>An address as listings show it.</summary>
   public static string address_text(long address) => $"0x{address:x4}";
}
