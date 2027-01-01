using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>Helpers of edits that the engine's checks can refuse.</summary>
public static class Edits
{
   /// <summary>Runs a check of the engine; what it refuses is a refused edit.</summary>
   public static T refuse<T>(Func<T> check)
   {
      try
      {
         return check();
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>What a check of the engine says, or null when it passes.</summary>
   public static string? problem(Action check)
   {
      try
      {
         check();
         return null;
      }
      catch (ManifestError e)
      {
         return e.Message;
      }
   }

   /// <summary>Makes a change; refused when a check that passed before fails after it.</summary>
   public static void guarded(Func<string?> check, Action change)
   {
      string? before = check();
      change();

      if (before is null && check() is string error)
      {
         throw new DocumentError(error);
      }
   }
}

/// <summary>Cells as manifests write them.</summary>
public static class Cells
{
   /// <summary>The cell [x, y] stands for, or null when it is none.</summary>
   public static Cell? of(object? value)
   {
      return value is JsonArray { Count: 2 } at && at[0] is long x && at[1] is long y &&
             x is >= int.MinValue and <= int.MaxValue && y is >= int.MinValue and <= int.MaxValue
         ? new Cell((int)x, (int)y)
         : null;
   }

   /// <summary>A cell as [x, y].</summary>
   public static JsonArray json(this Cell cell) => [(long)cell.x, (long)cell.y];
}
