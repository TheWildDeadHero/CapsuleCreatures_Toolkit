using System.Text;
using System.Text.Json;
using Jade.Cli.Probes;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Drawing;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli;

/// <summary>The command line: what the editor does, without a window.</summary>
internal static class Program
{
   private const int SUCCESS = 0;
   private const int FAILED = 1;
   private const int USAGE_ERROR = 2;

   private const string USAGE = """
      jade: CapsuleCreatures Studio's commands

      jade check FILE                      compile every map of a world
      jade render FILE MAP OUT.png         draw a map, border included
      jade edit FILE MAP ACTIONS.json      run the map editor's actions and save
      jade dump FILE                       print every map's compiled data as JSON
      jade serve                           answer the comparison's requests, one JSON object per line

      FILE is a world.json or a game's reference/project.json.
      """;

   private static int Main(string[] arguments)
   {
      try
      {
         return run(arguments);
      }
      catch (Exception e) when (e is DocumentError or ManifestError or JsonException or IOException or
                                     UnauthorizedAccessException)
      {
         Console.Error.WriteLine($"jade: {e.Message}");
         return FAILED;
      }
   }

   private static int run(string[] arguments)
   {
      switch (arguments)
      {
         case ["check", string file]:
            return check(open(file));

         case ["render", string file, string map, string output]:
            return render(open(file), map, output);

         case ["edit", string file, string map, string actions]:
            return edit(open(file), map, actions);

         case ["dump", string file]:
            return dump(open(file));

         case ["serve"]:
            return serve();

         default:
            Console.Error.WriteLine(USAGE);
            return USAGE_ERROR;
      }
   }

   private static World open(string file) => World.open(GameFile.world_path(file));

   private static int check(World world)
   {
      int failed = 0;

      foreach (string name in world.map_names)
      {
         string? error = world.compiled_map(name).error;
         failed += error is null ? 0 : 1;
         Console.WriteLine(error is null ? $"{name}: ok" : $"{name}: {error}");
      }

      return failed == 0 ? SUCCESS : FAILED;
   }

   private static int render(World world, string name, string output)
   {
      const int MARGIN = 4;
      Compiled<CompiledMap> result = world.compiled_map(name);

      if (result.value is not CompiledMap map)
      {
         throw new DocumentError(result.error!);
      }

      CellArea grid = map.grid;
      CellArea area = new(grid.x * MapFormat.CHUNK - MARGIN, grid.y * MapFormat.CHUNK - MARGIN,
                          grid.w * MapFormat.CHUNK + MARGIN + MARGIN, grid.h * MapFormat.CHUNK + MARGIN + MARGIN);
      PngFile.write(output, MapPicture.render(map, area));
      return SUCCESS;
   }

   private static int edit(World world, string map, string actions)
   {
      if (!world.map_names.Contains(map))
      {
         throw new DocumentError($"the world has no map {JsonText.repr(map)}");
      }

      if (JsonText.parse(File.ReadAllText(actions)) is not JsonArray listed)
      {
         throw new DocumentError("an actions file holds a list of actions");
      }

      MapSession session = new(world);
      session.status += Console.WriteLine;
      session.select_map(map);

      foreach (JsonObject action in listed.objects())
      {
         MapActions.run(session, action);
      }

      world.save_all();
      return SUCCESS;
   }

   private static int serve()
   {
      // UTF-8 without a mark on every system, whatever the console's own encoding is.
      UTF8Encoding encoding = new(false);
      using StreamReader input = new(Console.OpenStandardInput(), encoding);
      using StreamWriter output = new(Console.OpenStandardOutput(), encoding);
      ProbeTable.create().serve(input, output);
      return SUCCESS;
   }

   private static int dump(World world)
   {
      JsonObject maps = [];

      foreach (string name in world.map_names)
      {
         Compiled<CompiledMap> result = world.compiled_map(name);
         maps[name] = result.value is CompiledMap map ? CompiledDump.of(map, world.resolved_map(name)) : result.error;
      }

      Console.WriteLine(JsonText.format_flat(maps));
      return SUCCESS;
   }
}
