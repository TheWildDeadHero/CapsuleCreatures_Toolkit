using System.Reflection;
using System.Text;
using Jade.Core.Json;

namespace Jade.Core.Packages;

/// <summary>
/// The target packages that are part of this program: those of the toolkit's folder peridot/targets, taken in when it
/// is built, so no target is named in the code.
/// </summary>
internal static class TargetPackages
{
   private const string PREFIX = "packages/";
   private const string REGISTRY = PREFIX + "limits.json";
   private const string MANIFEST = "/target.json";

   /// <summary>Where a program a package carries lies, beside this program: a folder for each package.</summary>
   private const string CARRIED = "targets";

   private static readonly Assembly assembly = typeof(TargetPackages).Assembly;
   private static readonly Lazy<List<TargetPackage>> packages = new(read);
   private static readonly Lazy<JsonObject> registry = new(() => load(REGISTRY).child("limits")!);

   /// <summary>The name packages have for this computer's system.</summary>
   public static string system { get; } = OperatingSystem.IsWindows() ? "windows"
      : OperatingSystem.IsMacOS() ? "macos"
      : "linux";

   /// <summary>Every target a game can choose, this computer's kind first.</summary>
   public static IReadOnlyList<TargetPackage> games => packages.Value;

   /// <summary>Whether a platform of the engine has a package.</summary>
   public static bool has(string platform) => games.Any(package => package.platform == platform);

   /// <summary>The smallest value a limit has in the packages of a platform. One that leaves it out has the value of
   /// the list of all limits (peridot/limits.json).</summary>
   public static int limit(string platform, string key)
   {
      long usual = registry.Value.child(key)!.integer("default", 0);
      return (int)games.Where(package => package.platform == platform)
                       .Min(package => package.limits.integer(key, usual));
   }

   private static List<TargetPackage> read()
   {
      Dictionary<string, TargetPackage> written = assembly.GetManifestResourceNames()
         .Where(name => name.StartsWith(PREFIX, StringComparison.Ordinal) &&
                        name.EndsWith(MANIFEST, StringComparison.Ordinal))
         .Select(name => new TargetPackage(load(name))).ToDictionary(package => package.id);

      foreach (TargetPackage package in written.Values)
      {
         place_carried(package);
      }

      return written.Values.Select(package => whole(package, written)).Where(package => package.is_game)
                    .OrderByDescending(package => package.is_native).ThenBy(package => package.order)
                    .ThenBy(package => package.name, StringComparer.Ordinal).ToList();
   }

   private static TargetPackage whole(TargetPackage package, Dictionary<string, TargetPackage> written)
   {
      return package.data.text("extends") is string other ? package.extending(whole(written[other], written)) : package;
   }

   /// <summary>Gives the emulators a package carries their full paths, before another package takes them over.</summary>
   private static void place_carried(TargetPackage package)
   {
      string folder = Path.Combine(AppContext.BaseDirectory, CARRIED, package.id);

      foreach (JsonObject carried in (package.run.array("emulators") ?? []).objects()
                                     .SelectMany(emulator => (emulator.child("bundled") ?? []).Values)
                                     .OfType<JsonObject>())
      {
         carried["program"] = Path.Combine(folder, carried.text("program")!);
      }
   }

   private static JsonObject load(string name)
   {
      using StreamReader reader = new(assembly.GetManifestResourceStream(name)!, Encoding.UTF8);
      return (JsonObject)JsonText.parse(reader.ReadToEnd())!;
   }
}
