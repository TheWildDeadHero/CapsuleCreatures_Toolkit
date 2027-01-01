using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>The files of screen plans beside an asset manifest.</summary>
public static class PlanFiles
{
   /// <summary>How a plan's file name ends.</summary>
   public const string ENDING = ".screen.json";

   private const string FOLDER = "screens";
   private const string DEFAULT_ASSETS = "../assets.json";
   private const string ASSETS = "assets";

   /// <summary>The plans that name a manifest: those beside it, then those of its folder of screens.</summary>
   public static List<string> of(Document manifest)
   {
      return new[] { manifest.folder, Path.Combine(manifest.folder, FOLDER) }
         .Where(Directory.Exists).SelectMany(folder => Directory.GetFiles(folder, "*" + ENDING).Order(PythonText.order))
         .Where(path => read(path) is JsonObject data && data.text("schema") == ScreenPlan.SCHEMA &&
                        PathText.real(Path.Combine(Path.GetDirectoryName(path)!, data.text(ASSETS) ?? "")) ==
                        PathText.real(manifest.path))
         .Select(PathText.real).ToList();
   }

   /// <summary>The names of these plans.</summary>
   public static List<string> names(Document manifest)
   {
      return of(manifest).Select(path => read(path)?.text("name")).OfType<string>().ToList();
   }

   /// <summary>Writes a new plan into the manifest's folder of screens.</summary>
   /// <returns>Its file.</returns>
   /// <exception cref="DocumentError">The name is none, or the file exists.</exception>
   public static string create(Document manifest, string name)
   {
      PlanEdits.check_name(name);
      string path = Path.Combine(manifest.folder, FOLDER, name + ENDING);

      if (File.Exists(path))
      {
         throw new DocumentError($"{Path.GetFileName(path)} exists");
      }

      JsonText.save(path, empty(name, $"../{Path.GetFileName(manifest.path)}"));
      return path;
   }

   /// <summary>The file of the manifest a plan names.</summary>
   public static string manifest_of(Document plan)
   {
      return PathText.real(Path.Combine(plan.folder, plan.data.text(ASSETS) ?? DEFAULT_ASSETS));
   }

   /// <summary>A plan without layers.</summary>
   public static JsonObject empty(string name, string assets = DEFAULT_ASSETS)
   {
      JsonObject plan = new()
      {
         ["schema"] = ScreenPlan.SCHEMA, ["name"] = name, [ASSETS] = assets, ["mode"] = 0L,
      };

      foreach (string section in PlanFields.SECTIONS)
      {
         plan[section] = new JsonArray();
      }

      plan["steps"] = new JsonArray(PlanWords.default_steps);
      plan["transitions"] = PlanEdits.default_transitions();
      return plan;
   }

   private static JsonObject? read(string path)
   {
      try
      {
         return JsonText.load(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException or DocumentError)
      {
         return null;
      }
   }
}
