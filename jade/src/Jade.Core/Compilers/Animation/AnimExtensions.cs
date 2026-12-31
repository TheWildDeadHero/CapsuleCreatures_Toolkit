using System.Text.Json;
using Jade.Core.Compilers.Extensions;

namespace Jade.Core.Compilers.Animation;

/// <summary>The commands a game's opcode manifests (capsule.vm-ext/1) add to the animation scripts.</summary>
public static class AnimExtensions
{
   private const string PLAYER = "anim";

   /// <summary>The letter of each type of operand.</summary>
   private static readonly Dictionary<string, char> letters = new()
   {
      ["u8"] = 'b', ["s8"] = 'c', ["u16"] = 'h', ["s16"] = 's', ["u32"] = 'w', ["code"] = 'a', ["ref"] = 'w',
      ["battler"] = 'b', ["string"] = 'h', ["template"] = 'T', ["task"] = 'K', ["sound_task"] = 'S',
      ["callback"] = 'C', ["data"] = 'D', ["args"] = 'v',
   };

   /// <summary>The commands of the game, by opcode: name and the operands' letters.</summary>
   /// <exception cref="ManifestError">A manifest can't be read or is wrong.</exception>
   public static SortedDictionary<int, (string name, string signature)> signatures(IReadOnlyList<string> paths)
   {
      SortedDictionary<int, (string, string)> found = [];

      foreach (VmManifest manifest in paths.Count == 0 ? [] : read(paths))
      {
         if (manifest.key != PLAYER)
         {
            continue;
         }

         foreach ((int number, VmOp op) in manifest.ops.Where(one => one.Key >= AnimBank.FIRST_GAME_OPCODE))
         {
            found[number] = (op.name, string.Concat(op.operands.Select(operand => letters[operand.type])));
         }
      }

      return found;
   }

   private static List<VmManifest> read(IReadOnlyList<string> paths)
   {
      string current = paths[0];

      try
      {
         return VmManifestReader.read_all(paths.Select(path => current = path));
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new ManifestError(FileProblems.reason(e, current));
      }
   }
}
