using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>Files the world and its maps name besides maps and tilesets: encounter tables and the like.</content>
public sealed partial class World
{
   /// <summary>A file a manifest of the world names; one that isn't there yet starts with the next save.</summary>
   /// <param name="path">The file.</param>
   /// <param name="schema">Its schema.</param>
   /// <param name="empty">What a new one starts with.</param>
   public Document linked(string path, string schema, Func<JsonObject> empty)
   {
      return documents.TryGetValue(path, out Document? found) ? found
         : File.Exists(path) ? keep(path, workspace?.open(path, schema, this) ?? Document.open(path, schema))
         : start(path, schema, empty());
   }

   /// <summary>Starts a new file's document whose making can be undone with the group of edits it is part of.</summary>
   internal Document start_undoable(string path, string schema, JsonObject data)
   {
      Document made = start(path, schema, data);
      EditGroup.current?.on_undo(() =>
      {
         documents.Remove(path);
         workspace?.forget(made);
      });
      EditGroup.current?.on_redo(() => keep(path, workspace?.adopt(made, this) ?? made));
      return made;
   }

   /// <summary>A file named in the world's own manifest, as a full path.</summary>
   public string full_path(string relative) => resolve(relative);

   /// <summary>A map's file.</summary>
   public string map_path(string name) => path_of("maps", name);

   /// <summary>Whether a file exists or is open: a new one can't have its name.</summary>
   public bool is_taken(string path) => File.Exists(path) || documents.ContainsKey(path);

   /// <summary>The species and highest level of the game's battle data, or what an encounter can be without any.
   /// </summary>
   /// <exception cref="DocumentError">The battle data can't be read.</exception>
   public BattleNames? battle_names()
   {
      return file.data.text("battle") is string battle
         ? Edits.refuse(() => BattleNames.load(resolve(battle), new WorldFiles(open_data())))
         : null;
   }
}
