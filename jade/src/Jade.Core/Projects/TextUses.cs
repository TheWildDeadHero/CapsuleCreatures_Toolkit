using System.Text.Json;
using System.Text.RegularExpressions;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Text;

namespace Jade.Core.Projects;

/// <summary>A text the player reads.</summary>
/// <param name="where">Where the game's data has it.</param>
/// <param name="text">The text.</param>
/// <param name="is_markup">Whether braces in it have a meaning.</param>
internal readonly record struct TextUse(string where, string text, bool is_markup);

/// <summary>Finds the texts in a game's data files, to check its code page against them.</summary>
internal static partial class TextUses
{
   /// <summary>The battle's lists with names, and what one entry is called.</summary>
   private static readonly OrderedDictionary<string, string> named_lists = new()
   {
      ["types"] = "type", ["categories"] = "category", ["moves"] = "move", ["species"] = "species",
      ["parties"] = "party", ["presenters"] = "presenter", ["passives"] = "passive", ["items"] = "item",
      ["statuses"] = "status", ["weathers"] = "weather", ["traits"] = "trait", ["formats"] = "format",
   };

   private static readonly OrderedDictionary<string, string> condition_lists = new()
   {
      ["volatiles"] = "volatile", ["side_conditions"] = "side condition", ["field_conditions"] = "field condition",
   };

   private static readonly string[] presenter_texts = ["intro", "defeat", "victory"];

   /// <summary>Every text of a game, from the files its project names.</summary>
   public static List<TextUse> of(Document project)
   {
      return ProjectManifest.files_of(project).Where(file => File.Exists(file.Value)).SelectMany(file => file.Key switch
      {
         "maps" => world_texts(file.Value),
         "assets" => asset_texts(file.Value),
         "scripts" => script_texts(file.Value),
         "battle" => battle_texts(file.Value),
         _ => [],
      }).ToList();
   }

   /// <summary>The characters a code page lacks, and where the game uses them.</summary>
   public static OrderedDictionary<string, List<string>> missing(Document project, CodePage page)
   {
      OrderedDictionary<string, List<string>> found = [];

      foreach (TextUse use in of(project))
      {
         foreach (string character in PageText.unmapped(page, use.is_markup ? plain(use.text) : use.text))
         {
            found.TryAdd(character, []);
            found[character].Add(use.where);
         }
      }

      return found;
   }

   /// <summary>A text without its markup.</summary>
   private static string plain(string text)
   {
      try
      {
         text = CodePage.expand_terms(text, "text", null);
      }
      catch (ManifestError)
      {
         // The compiler reports unknown concepts; the letters around them still count.
      }

      return markup().Replace(text, "");
   }

   private static JsonObject read(string path)
   {
      try
      {
         return JsonText.load(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException or DocumentError)
      {
         return [];
      }
   }

   private static IEnumerable<TextUse> world_texts(string path)
   {
      return from entry in read(path).child("locations") ?? []
             where (entry.Value as JsonObject)?.text("name") is not null
             select new TextUse($"world: location {entry.Key}", ((JsonObject)entry.Value!).text("name")!, false);
   }

   private static IEnumerable<TextUse> asset_texts(string path)
   {
      return from asset in read(path).array("assets")?.objects() ?? []
             where asset.text("kind") == "text" && asset.text("text") is not null
             select new TextUse($"assets: {shown(asset.get("key"))}", asset.text("text")!, false);
   }

   private static List<TextUse> script_texts(string path)
   {
      List<TextUse> found = [];

      foreach (string source in (read(path).array("sources") ?? []).Select(shown))
      {
         try
         {
            string text = File.ReadAllText(Path.Combine(Path.GetDirectoryName(path)!, source));
            found.AddRange(from token in new ScriptLexer(text, source, ScriptVmTable.of_engine().keywords).tokens()
                           where token.kind == TokenKind.Text
                           select new TextUse($"scripts: {source} line {token.line}", token.text, false));
         }
         catch (Exception e) when (e is IOException or UnauthorizedAccessException or ManifestError)
         {
            // The script compiler reports sources that cannot be read.
         }
      }

      return found;
   }

   // -- battle data -----------------------------------------------------------------------------------------------

   private static List<TextUse> battle_texts(string path)
   {
      JsonObject battle;

      try
      {
         battle = BattleManifest.load(path).data;
      }
      catch (ManifestError)
      {
         battle = read(path);
      }

      return
      [
         .. named_lists.SelectMany(kind => entry_texts(battle, kind.Key, kind.Value)),
         .. condition_lists.SelectMany(kind => entry_texts(battle, kind.Key, kind.Value)),
         .. texts_of(battle, "messages", "battle: message"),
         .. label_texts(battle),
         .. term_texts(battle),
      ];
   }

   private static IEnumerable<TextUse> entry_texts(JsonObject battle, string list, string word)
   {
      foreach (JsonObject entry in battle.array(list)?.objects() ?? [])
      {
         string? name = entry.text("name");

         if (name is null && condition_lists.ContainsKey(list))
         {
            continue;
         }

         string where = $"battle: {word} {name ?? "None"}";

         if (name is not null)
         {
            yield return new TextUse(where, name, false);
         }

         foreach (string key in presenter_texts.Where(key => list == "presenters" && entry.text(key) is not null))
         {
            yield return new TextUse($"{where} {key}", entry.text(key)!, true);
         }

         if (list is "statuses" or "weathers" || condition_lists.ContainsKey(list))
         {
            foreach (TextUse use in texts_of(entry, "texts", where))
            {
               yield return use;
            }
         }
      }
   }

   private static IEnumerable<TextUse> texts_of(JsonObject data, string key, string where)
   {
      return from entry in data.child(key) ?? []
             where entry.Value is string
             select new TextUse($"{where} {entry.Key}", (string)entry.Value!, true);
   }

   private static IEnumerable<TextUse> label_texts(JsonObject battle)
   {
      foreach (JsonObject stat in battle.array("stats")?.objects().Where(s => s.text("label") is not null) ?? [])
      {
         yield return new TextUse($"battle: stat {shown(stat.get("name"))} label", stat.text("label")!, false);
      }

      foreach (JsonObject stage in battle.array("stages")?.objects() ?? [])
      {
         object? name = stage.get("name", stage.get("stat"));

         if (stage.text("label") is string label)
         {
            yield return new TextUse($"battle: stage {shown(name)} label", label, false);
         }
         else if (!stage.ContainsKey("stat") && name is string text)
         {
            yield return new TextUse($"battle: stage {text} name", text, false);
         }
      }

      foreach (JsonObject resource in battle.array("resources")?.objects().Where(r => r.text("name") is not null) ?? [])
      {
         if (resource.get("label", resource["name"]) is string label)
         {
            yield return new TextUse($"battle: resource {resource.text("name")} label", label, false);
         }
      }
   }

   private static IEnumerable<TextUse> term_texts(JsonObject battle)
   {
      if (battle.text("schema") != "capsule.battle/1")
      {
         yield break;
      }

      JsonObject given = battle.child("terms") ?? [];
      string rule = given.text(BattleMessages.PLURAL_KEY) is { Length: > 0 } named
         ? named : BattleMessages.PLURAL_RULES[0];

      foreach ((string concept, object? usual) in BattleMessages.compile_terms(new JsonObject(), "terms"))
      {
         (string one, string many) = words_of((JsonObject)usual!, given.get(concept), rule);
         yield return new TextUse($"battle: term {concept} (one)", one, false);
         yield return new TextUse($"battle: term {concept} (many)", many, false);
      }
   }

   /// <summary>A concept's words; what the battle gives counts only when it is complete.</summary>
   private static (string one, string many) words_of(JsonObject usual, object? given, string rule)
   {
      JsonObject? own = given is string word ? new JsonObject { ["one"] = word } : given as JsonObject;
      return own?.text("one") is string one && own.get("many", BattleMessages.plural_of(one, rule)) is string many
         ? (one, many)
         : (usual.text("one")!, usual.text("many")!);
   }

   private static string shown(object? value) => value as string ?? JsonText.repr(value);

   [GeneratedRegex(@"\{[^{}]*\}")]
   private static partial Regex markup();
}
