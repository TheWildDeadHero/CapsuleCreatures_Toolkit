using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>Moves the structure of a battle that is one file into a file of its own.</summary>
internal static class BattleSplit
{
   /// <summary>Writes the structure beside the battle and takes it out of the battle.</summary>
   /// <param name="path">The battle's file.</param>
   /// <returns>The structure's file.</returns>
   public static string run(string path)
   {
      string name = BattleSource.structure_file_for(Path.GetFileName(path));
      string target = Path.Combine(Path.GetDirectoryName(Path.GetFullPath(path))!, name);

      if (File.Exists(target))
      {
         throw new DocumentError($"{path}: {target} exists already; nothing written");
      }

      try
      {
         (JsonObject battle, JsonObject structure) = BattleSource.split(JsonText.load(path), name);
         JsonText.save(target, structure);
         JsonText.save(path, battle);
         return target;
      }
      catch (ManifestError error)
      {
         throw new DocumentError($"{path}: {error.Message}");
      }
   }
}
