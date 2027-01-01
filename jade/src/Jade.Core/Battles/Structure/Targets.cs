using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The platforms a game is made for.</summary>
internal static class Targets
{
   private const string KEY = "targets";

   /// <summary>The platforms of a game that names none.</summary>
   public static readonly IReadOnlyList<string> USUAL = [PlatformLimits.DEFAULT_PLATFORM];

   /// <summary>The platforms named by the project a file belongs to.</summary>
   /// <exception cref="DocumentError">The project names an unknown one.</exception>
   public static List<string> of(string path)
   {
      if (Projects.GameProject.find(path) is not string project)
      {
         return [.. USUAL];
      }

      object? given;

      try
      {
         given = JsonText.load(project).get(KEY);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Text.Json.JsonException)
      {
         throw new DocumentError($"cannot read {project}: {e.Message}");
      }

      return given switch
      {
         null => [.. USUAL],
         JsonArray { Count: > 0 } list when list.All(one => one is string text
                                                     && PlatformLimits.PLATFORMS.Contains(text))
            => list.Cast<string>().Distinct().ToList(),
         _ => throw new DocumentError($"{project}: {KEY} lists platforms " +
                                      $"({string.Join(", ", PlatformLimits.PLATFORMS)}), " +
                                      $"got {JsonText.repr(given)}"),
      };
   }

   /// <summary>The smallest of a limit on some platforms.</summary>
   public static int least(IReadOnlyList<string>? targets, Func<PlatformLimits, int> limit)
   {
      return (targets ?? USUAL).Min(one => limit(PlatformLimits.of(one)));
   }
}
