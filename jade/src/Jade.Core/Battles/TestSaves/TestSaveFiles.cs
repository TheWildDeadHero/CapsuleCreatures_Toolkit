using Jade.Core.Battles.Bench;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Saves;
using Jade.Core.Text;

namespace Jade.Core.Battles.TestSaves;

/// <summary>The test saves of a game: a bag, boxes and more to begin a play test with.</summary>
internal static class TestSaveFiles
{
   private const string SCHEMA = "capsule.testsave/1";
   private const string FOLDER = "testsaves";
   private const string SUFFIX = ".json";
   private const byte SEVERAL_NURSERIES = 2;

   /// <summary>The test saves' files.</summary>
   public static List<string> all(BattleProject project)
   {
      string from = folder(project);
      return !Directory.Exists(from) ? []
         : Directory.EnumerateFiles(from, "*" + SUFFIX).Order(PythonText.order).ToList();
   }

   /// <summary>Makes an empty test save.</summary>
   /// <exception cref="DocumentError">The name is no file name, or exists.</exception>
   public static Document create(BattleProject project, string name)
   {
      string stem = name.Trim();
      stem = stem.EndsWith(SUFFIX, StringComparison.Ordinal) ? stem[..^SUFFIX.Length] : stem;

      if (stem.Length == 0 || Path.GetFileName(stem) != stem || stem.StartsWith('.'))
      {
         throw new DocumentError($"{Checks.quote(name)}: a test save's name is a plain file name (no folders)");
      }

      string path = Path.Combine(folder(project), stem + SUFFIX);

      if (File.Exists(path))
      {
         throw new DocumentError($"{Path.GetFileName(path)} already exists");
      }

      Directory.CreateDirectory(folder(project));
      Document made = new(new JsonObject { ["schema"] = SCHEMA, ["pockets"] = new JsonObject() }, path, SCHEMA);
      made.save();
      return made;
   }

   /// <summary>Opens a test save.</summary>
   public static Document open(string path) => Document.open(path, SCHEMA);

   /// <summary>What of a test save doesn't fit the battle.</summary>
   public static List<string> problems(Document save, BattleProject project)
   {
      return
      [
         .. SaveBag.problems(save, project), .. SaveBoxes.problems(save, project), .. SaveSteps.problems(save, project),
         .. SaveNursery.problems(save, project), .. GameBlock.check(save),
      ];
   }

   /// <summary>The save as the engine reads it.</summary>
   /// <exception cref="DocumentError">It doesn't fit the battle, or the battle or the scripts don't
   /// compile.</exception>
   public static byte[] image(Document save, BattleProject project)
   {
      List<string> wrong = problems(save, project);

      if (wrong.Count > 0)
      {
         throw new DocumentError($"the test save does not check: {string.Join("; ", wrong)}");
      }

      (BattleInfo? compiled, string? problem) = project.compile(platform(project));
      BattleInfo battle = compiled ?? throw new DocumentError($"the battle data does not compile: {problem}");
      SaveSections made = new(battle);
      List<SaveShape> shapes = script_shapes(project);
      Dictionary<string, long> steps = SaveSteps.variables(save);

      if (steps.Count > 0 && shapes.Count == 0)
      {
         throw new DocumentError("the test save's step counters need the game's scripts (their implicit variables)");
      }

      SaveImage image = new(1, new Dictionary<string, byte[]>
      {
         ["bag"] = made.bag(bag(save, battle)), ["party"] = made.party(),
         ["boxes"] = made.boxes(SaveBoxes.records(save, battle), SaveBoxes.current(save)),
         ["script"] = SaveSections.scripts(shapes, steps),
         ["nursery"] = made.nurseries(SaveNursery.records(save, battle)), ["contacts"] = made.contacts(),
      })
      {
         versions = battle.combine.nurseries.Count > 1
            ? new Dictionary<string, byte> { ["nursery"] = SEVERAL_NURSERIES } : new Dictionary<string, byte>(),
      };
      return GameBlock.with_block(image.bytes(), save);
   }

   /// <summary>The shapes of the scripts' part of a save; none for a game without scripts.</summary>
   public static List<SaveShape> script_shapes(BattleProject project)
   {
      try
      {
         return project.scripts_file is string scripts ? SaveShapes.of(scripts) : [];
      }
      catch (DocumentError error)
      {
         throw new DocumentError($"the game's scripts do not compile: {error.Message}");
      }
   }

   private static string folder(BattleProject project) => Path.Combine(ScenarioFiles.game_folder(project), FOLDER);

   private static string? platform(BattleProject project)
   {
      try
      {
         return project.targets().FirstOrDefault();
      }
      catch (DocumentError)
      {
         return null;
      }
   }

   private static Dictionary<int, List<(int item, int count)>> bag(Document save, BattleInfo battle)
   {
      List<string> pockets = battle.inventory.pockets.Select(one => one.name).ToList();
      IReadOnlyList<string> items = battle.names["items"];
      return SaveBag.of(save).ToDictionary(
         one => pockets.IndexOf(one.Key),
         one => one.Value.Select(slot => (Checks.position(items, slot.get(SaveBag.ITEM)) + 1,
                                          (int)slot.integer(SaveBag.COUNT, 0))).ToList());
   }
}
