using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>
/// Functions of Jade the comparison with the Python editor calls: "jade serve" reads one JSON request per line,
/// {"call": NAME, ...arguments}, and answers each with a line, {"result": VALUE} or {"error": TEXT}.
/// </summary>
internal sealed class ProbeTable
{
   private readonly Dictionary<string, Func<JsonObject, object?>> probes = [];

   /// <summary>Every probe. A part of the editor adds its own in a file of its own.</summary>
   public static ProbeTable create()
   {
      ProbeTable table = new();
      TextProbes.add(table);
      ScriptProbes.add(table);
      ProjectProbes.add(table);
      BuildProbes.add(table);
      GameProbes.add(table);
      PluginProbes.add(table);
      TextTableProbes.add(table);
      SaveProbes.add(table);
      RulesetProbes.add(table);
      EffectProbes.add(table);
      BattleProbes.add(table);
      AssetProbes.add(table);
      SequenceProbes.add(table);
      AnimationProbes.add(table);
      AssetEditProbes.add(table);
      DoorProbes.add(table);
      ImageProbes.add(table);
      BoxProbes.add(table);
      ScreenProbes.add(table);
      AudioProbes.add(table);
      AudioEditProbes.add(table);
      ListeningProbes.add(table);
      AudioRenderProbes.add(table);
      WorldProbes.add(table);
      TilesetProbes.add(table);
      RuleProbes.add(table);
      PlacedProbes.add(table);
      RenameProbes.add(table);
      EncounterProbes.add(table);
      LocationProbes.add(table);
      ImportProbes.add(table);
      FieldProbes.add(table);
      RegionProbes.add(table);
      BestiaryProbes.add(table);
      return table;
   }

   /// <summary>Adds a function under a name such as "text.encode".</summary>
   public void add(string name, Func<JsonObject, object?> run) => probes.Add(name, run);

   /// <summary>Answers requests until the input ends.</summary>
   public void serve(TextReader input, TextWriter output)
   {
      while (input.ReadLine() is string line)
      {
         output.WriteLine(JsonText.format_flat(answer((JsonObject)JsonText.parse(line)!)));
         output.Flush();
      }
   }

   private JsonObject answer(JsonObject request)
   {
      try
      {
         return new JsonObject { ["result"] = probes[request.text("call")!](request) };
      }
      catch (Exception e) when (e is ManifestError or DocumentError or JsonException or IOException)
      {
         return new JsonObject { ["error"] = e.Message };
      }
      catch (Exception e)
      {
         // Anything else is a fault of the port: the comparison shows where.
         return new JsonObject { ["crash"] = e.ToString() };
      }
   }
}
