using Jade.Core.Documents;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>Asks which maps and tilesets come from another world, and shows what they bring.</summary>
/// <param name="world">The world they go into.</param>
/// <param name="source">The world they are from.</param>
internal sealed class ImportForm(World world, World source) : Panel
{
   private const double LIST_HEIGHT = 260;

   private readonly HashSet<string> maps = [];
   private readonly HashSet<string> tilesets = [];

   /// <summary>What it says above everything else, or null.</summary>
   public string? introduction { get; init; }

   /// <summary>Whether every map starts ticked.</summary>
   public bool takes_every_map
   {
      init
      {
         if (value)
         {
            maps.UnionWith(source.map_names);
         }
      }
   }

   /// <summary>The maps ticked, in the world's order.</summary>
   public List<string> chosen_maps => source.map_names.Where(maps.Contains).ToList();

   /// <summary>The tilesets ticked, in the world's order.</summary>
   public List<string> chosen_tilesets => source.tileset_names.Where(tilesets.Contains).ToList();

   /// <inheritdoc/>
   public override string id => "import";

   /// <inheritdoc/>
   public override string title => $"Import from {Path.GetFileName(source.file.folder)}";

   /// <summary>What is ticked, planned; null while it can't be imported.</summary>
   public ImportPlan? plan { get; private set; }

   /// <inheritdoc/>
   public override Node view()
   {
      string text = "Nothing ticked yet.";
      TextStyle style = TextStyle.Normal;
      plan = null;

      if (maps.Count + tilesets.Count > 0)
      {
         try
         {
            plan = ImportPlan.of(world, source, chosen_maps, chosen_tilesets);
            text = string.Join('\n', plan.lines());
         }
         catch (DocumentError e)
         {
            (text, style) = ($"Can't import: {e.Message}", TextStyle.Error);
         }
      }

      return new Column(
         new Column(introduction is null ? [] : [new Label(introduction)]),
         new Label("Tick what to import. A map brings the tilesets it draws from, their sheet images and the " +
                   "behaviors its cells use."),
         new Row(list("Maps", source.map_names, maps), list("Tilesets", source.tileset_names, tilesets)),
         new Label(text, style) { key = "preview", selectable = true });
   }

   private Column list(string heading, IReadOnlyList<string> names, HashSet<string> ticked)
   {
      void tick(string name, bool on)
      {
         _ = on ? ticked.Add(name) : ticked.Remove(name);
         refresh();
      }

      return new Column(new Label(heading), new EntryList(
         names.Select(name => new ListEntry(name, name) { ticked = ticked.Contains(name) }).ToList(), null, _ => { })
      {
         key = heading, tick = tick, height = LIST_HEIGHT,
      })
      {
         weight = 1,
      };
   }
}
