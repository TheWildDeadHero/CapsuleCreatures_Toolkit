using Jade.Core.Worlds;

namespace Jade.Core.Tests;

/// <summary>A small world in a folder of its own: two tilesets of plain shapes and one map.</summary>
internal sealed class TestWorld : IDisposable
{
   private const string WORLD = """
      {"schema": "capsule.world/1", "id": "test", "behaviors": [{"name": "normal"}, {"name": "water"}],
       "tilesets": {"ground": "ground.json", "extra": "extra.json"}, "maps": {"field": "field.json"}}
      """;

   private const string GROUND = """
      {"schema": "capsule.tileset/2", "id": "ground",
       "sheets": [{"name": "s", "palette": ["#ff0000", "#00ff00"], "size": [16, 8],
                   "shapes": [{"shape": "rect", "color": 1, "w": 8}, {"shape": "rect", "color": 2, "x": 8, "w": 4}]}],
       "metatiles": [{"name": "red", "tiles": ["s:0", "s:0", "s:0", "s:0"]},
                     {"name": "mixed", "tiles": ["s:1", "s:1h", "s:1", null]}]}
      """;

   private const string EXTRA = """
      {"schema": "capsule.tileset/2", "id": "extra",
       "sheets": [{"name": "s", "palette": ["#0000ff"], "size": [8, 8], "shapes": [{"shape": "rect", "color": 1}]}],
       "metatiles": [{"name": "blue", "tiles": ["s:0", null, null, "s:0"]}]}
      """;

   private const string FIELD = """
      {"schema": "capsule.map/2", "id": "field", "tilesets": ["ground"],
       "layers": [{"bg": 3, "priority": 3}, {"bg": 1, "priority": 1}], "metatiles": [], "chunks": [],
       "border": {"size": [1, 1], "layers": [[null], [null]]}}
      """;

   private readonly string folder = Directory.CreateTempSubdirectory("jade-test-").FullName;

   public TestWorld()
   {
      File.WriteAllText(path("world.json"), WORLD);
      File.WriteAllText(path("ground.json"), GROUND);
      File.WriteAllText(path("extra.json"), EXTRA);
      File.WriteAllText(path("field.json"), FIELD);
   }

   public string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   public World open() => World.open(path("world.json"));

   public void Dispose() => Directory.Delete(folder, true);
}
