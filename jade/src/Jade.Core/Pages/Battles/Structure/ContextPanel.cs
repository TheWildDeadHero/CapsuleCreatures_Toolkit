using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The names a battle's surroundings have in effect logic.</summary>
internal sealed class ContextPanel(BattlePage page) : BattlePanel(page)
{
   private const string NOTE =
      "The game fills a battle's context when it sets the battle up (battle::Setup::context: the encounter method " +
      "that started it, the map's kind, its kind of battle); effect logic compares it with these names, a recruit " +
      "device's " +
      "logic for example (`if field.map_kind == deep { recruit holder 35; }`). The time of day is the game's clock. " +
      "Encounter methods and map kinds are the world's, in its order. Changing one name in its place renames it: the " +
      "logic and the plugins' data naming it follow; a name still in use cannot be taken out.";

   private string result = "";

   /// <inheritdoc/>
   public override string id => "battle_context";

   /// <inheritdoc/>
   public override string title => "Battle context";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Scroll(Fields.column([
         Fields.note(NOTE), .. Contexts.READS.Select(one => field(battle, one.Key, one.Value)),
         new Button("Copy from a world...", () => start(copy_from_world))
         { tip = "Fill the encounter methods and map kinds from a world manifest" },
         new Label(result) { selectable = true, key = "result" }]));
   }

   private Row field(BattleProject battle, string key, string read)
   {
      bool is_given = Contexts.is_given(battle, key);
      return new Row(
         new TextField($"{key} ({read})", string.Join(", ", Contexts.names(battle, key)),
                       text => set(key, Asked.names(text)))
         {
            tip = $"Names in order, comma separated ({read} == NAME)", placeholder = is_given ? "" : "none", weight = 1,
         },
         new Button("Clear", () => edit($"Clear battle context {key}", () => Contexts.set_names(project, key, null)))
         { tip = "Take the list out", enabled = is_given }) { key = key };
   }

   private void set(string key, List<string> names)
   {
      List<string> before = Contexts.names(project, key);

      if (names.SequenceEqual(before) && (names.Count == 0 || Contexts.is_given(project, key)))
      {
         return;
      }

      List<string> followed = [];

      if (edit($"Battle context {key}", () => followed = Contexts.set_names(project, key, names)) &&
          Contexts.renamed(before, names) is (string old, string name))
      {
         string world = key is BattleContext.ENCOUNTER_METHODS or BattleContext.MAP_KINDS
            ? " The world names its own list: rename it there too." : "";
         result = $"Renamed {old} to {name}: {followed.Count} place(s) naming it followed.{world}";
         refresh();
      }
   }

   private async Task copy_from_world()
   {
      if (await host.open_file(new FileQuestion("World manifest", ".json") { name = "world.json" }) is not string path)
      {
         return;
      }

      JsonObject world = JsonText.load(path) as JsonObject ?? throw new DocumentError($"{path}: not a world manifest");
      edit("Battle context from the world", () => Contexts.take_from(project, world));
      List<string> differences = Contexts.differences(project, world);
      result = differences.Count > 0 ? string.Join("; ", differences) : "The battle context agrees with the world.";
      refresh();
   }
}
