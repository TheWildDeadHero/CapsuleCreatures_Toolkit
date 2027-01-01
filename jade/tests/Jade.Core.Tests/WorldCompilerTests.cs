using Jade.Core.Json;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public sealed class WorldCompilerTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly World world;

   public WorldCompilerTests()
   {
      world = files.open();
      world.file.edit("Start", () => world.file.data["start"] =
         JsonText.parse("""{"map": "field", "x": 0, "y": 0, "facing": "down"}"""));
   }

   public void Dispose() => files.Dispose();

   [Fact]
   public void a_small_world_compiles() => Assert.Null(world.validate());

   [Fact]
   public void an_unsaved_mistake_is_named()
   {
      world.map("field").edit("Break", () => world.map("field").data["tilesets"] =
         new JsonArray(["nowhere"]));
      Assert.Contains("nowhere", world.validate());
   }
}
