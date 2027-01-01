using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>What follows a save of the world's file.</content>
public sealed partial class World
{
   /// <summary>The names field actions are used on, as the world on disk has them.</summary>
   private Dictionary<string, List<string>> saved_names = [];

   /// <summary>Raised when a save changed the game's field actions, with a line per action.</summary>
   public event Action<IReadOnlyList<string>>? followed;

   /// <summary>A file's document when a page of the game has it open, else one of its own.</summary>
   internal Document shared(string path, string schema) => workspace?.find(path) ?? Document.open(path, schema);

   private void watch_saves()
   {
      saved_names = FieldActionTargets.names(file.dirty ? on_disk() : file.data);
      file.changed += note_save;
   }

   private void note_save()
   {
      // Every change leaves unsaved work behind but a save.
      if (file.dirty)
      {
         return;
      }

      Dictionary<string, List<string>> before = saved_names;
      saved_names = FieldActionTargets.names(file.data);

      if (FieldActionTargets.follow(this, before, saved_names) is { Count: > 0 } changed)
      {
         followed?.Invoke(changed);
      }
   }

   private JsonObject on_disk()
   {
      try
      {
         return File.Exists(file.path) ? JsonText.load(file.path) : [];
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return [];
      }
   }
}
