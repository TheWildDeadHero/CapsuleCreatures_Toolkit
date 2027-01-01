using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Games;

/// <summary>
/// A new game's first scene: the player walks on the start map. It makes the game build and run at once.
/// </summary>
internal static partial class StarterScene
{
   private const string SOURCE = "src/game.cpp";
   private const string ASSETS = "data/assets.json";
   private const string ASSETS_SCHEMA = "capsule.assets/1";

   /// <summary>Adds the scene's source, the player's sprite and the ROM header.</summary>
   /// <param name="game">The game's folder.</param>
   /// <param name="project">The project manifest; it is changed and not saved.</param>
   /// <param name="name">The game's name for the user.</param>
   public static void add(string game, JsonObject project, string name)
   {
      string source = PlainPath.below(game, SOURCE);

      if (Path.Exists(source))
      {
         throw exists_already(source);
      }

      string text = source_text(name);
      add_player(game, project, GameNames.build(name));
      Directory.CreateDirectory(Path.GetDirectoryName(source)!);
      File.WriteAllText(source, text);
      project.Remove("rom");
      project.Remove("sources");
      int after = project.IndexOf("editor");
      int place = after < 0 ? project.Count : after + 1;
      project.Insert(place, "rom", new JsonObject
      {
         ["title"] = GameNames.rom_title(name), ["code"] = GameNames.ROM_CODE, ["maker"] = "00",
      });
      project.Insert(place + 1, "sources", new JsonArray { SOURCE });
   }

   /// <summary>The scene's source for a game's name.</summary>
   public static string source_text(string name)
   {
      string text = BuiltInFiles.text("scene/game.cpp.in").Replace("@GAME_TITLE@", GameNames.shown_title(name));
      return mark().Match(text) is { Success: true } left
         ? throw new DocumentError($"the scene template has a mark nothing fills: {left.Value}")
         : text;
   }

   private static DocumentError exists_already(string path)
   {
      return new DocumentError($"{path} exists already: a new game starts in a new folder");
   }

   private static void add_player(string game, JsonObject project, string build_name)
   {
      JsonObject player = (JsonObject)JsonText.parse(BuiltInFiles.text("scene/player.json"))!;
      string path;
      JsonObject data;

      if (project.text("assets") is { Length: > 0 } named)
      {
         path = PlainPath.below(game, named);
         data = PlainPath.read(path) is JsonObject found && found.text("schema") == ASSETS_SCHEMA ? found
            : throw new DocumentError($"{path}: not an asset manifest ({ASSETS_SCHEMA})");
      }
      else
      {
         path = PlainPath.below(game, ASSETS);

         if (Path.Exists(path))
         {
            throw exists_already(path);
         }

         data = new JsonObject
         {
            ["schema"] = ASSETS_SCHEMA,
            ["id"] = $"{build_name}_assets",
            ["editor"] = new JsonObject
            {
               ["notes"] = "The game's art. sprite:PLAYER is the player's sprite in the first scene " +
                           "(src/game.cpp): simple shapes, replace them.",
            },
            ["assets"] = new JsonArray(),
         };
         int battle = project.IndexOf("battle");
         project.Insert(battle < 0 ? project.Count : battle, "assets", ASSETS);
      }

      JsonArray assets = data.array_or_new("assets");

      if (assets.objects().Any(asset => asset.text("key") == player.text("key")))
      {
         throw new DocumentError($"{path} has an asset {JsonText.repr(player.text("key"))} already");
      }

      assets.Add(player);
      JsonText.save(path, data);
   }

   [GeneratedRegex("@[A-Z_]+@")]
   private static partial Regex mark();
}
