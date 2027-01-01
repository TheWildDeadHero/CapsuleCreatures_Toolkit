using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>A tab about one map: the one of the Map tab, or another picked here.</summary>
/// <param name="page">The page it is on.</param>
public abstract class MapTabPanel(WorldPage page) : WorldPanel(page)
{
   private string? picked_map;
   private bool was_world_edited;

   /// <inheritdoc/>
   public override Document? undo_document => was_world_edited ? world?.file : map;

   /// <summary>Whether it shows the map of the Map tab.</summary>
   public bool follows { get; private set; } = true;

   /// <summary>The map shown, or null.</summary>
   public string? map_name
   {
      get
      {
         string? wanted = follows ? session?.map_name : picked_map;
         return wanted is not null && world!.map_names.Contains(wanted) ? wanted : world?.map_names.FirstOrDefault();
      }
      set
      {
         (follows, picked_map) = (false, value);
         map_changed();
         refresh();
      }
   }

   /// <summary>The map's document, or null.</summary>
   protected Document? map => map_name is string name && world!.map_problem(name) is null ? world.map(name) : null;

   /// <summary>Another map is shown: what was picked is gone.</summary>
   protected virtual void map_changed()
   {
   }

   /// <summary>The row that picks the map.</summary>
   protected Row map_row(World open)
   {
      return new Row(Choice.of("Map", open.map_names, map_name, name => map_name = name) with { key = "map",
                                                                                               weight = 1 },
                     follow_check());
   }

   /// <summary>The tick that makes it show the Map tab's map.</summary>
   protected Check follow_check()
   {
      return new Check("Follow the Map tab", follows, on =>
      {
         picked_map = map_name;
         follows = on;
         map_changed();
         refresh();
      });
   }

   /// <summary>Edits the map as one undo step.</summary>
   protected bool edit_map(string label, Action<JsonObject> change)
   {
      was_world_edited = false;
      return map is Document document && attempt(() => document.edit(label, () => change(document.data)));
   }

   /// <inheritdoc/>
   protected override bool edit_world(string label, Action<JsonObject> change)
   {
      was_world_edited = true;
      return base.edit_world(label, change);
   }

   /// <summary>Edits the world file and maps together; what is called makes the undo step.</summary>
   protected bool edit_world_and_maps(Action<World> change)
   {
      was_world_edited = true;
      return world is World open && attempt(() => change(open));
   }
}
