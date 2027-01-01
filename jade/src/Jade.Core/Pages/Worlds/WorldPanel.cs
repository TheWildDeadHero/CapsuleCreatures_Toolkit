using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>A tab of the World page besides the map.</summary>
/// <param name="page">The page it is on.</param>
public abstract class WorldPanel(WorldPage page) : PagePanel
{
   /// <summary>The page.</summary>
   protected WorldPage page { get; } = page;

   /// <summary>The open world, or null.</summary>
   protected World? world => page.session?.world;

   /// <summary>The map editor's state, or null.</summary>
   protected MapSession? session => page.session;

   /// <inheritdoc/>
   public override Node view() => world is World open ? view(open) : new Label("No world is open.");

   /// <summary>What the panel shows while a world is open.</summary>
   protected abstract Node view(World open);

   /// <summary>Says why a button does nothing now.</summary>
   /// <param name="action">What it would do.</param>
   /// <param name="missing">What has to be chosen first.</param>
   protected void explain(string action, string missing)
   {
      say($"{action}: {(world is null ? "no world is open" : $"no {missing} is chosen")}");
   }

   /// <summary>Changes the world file, as one undo step.</summary>
   protected virtual bool edit_world(string label, Action<Json.JsonObject> change)
   {
      if (world is not World open)
      {
         return false;
      }

      int before = open.file.revision;
      bool is_done = attempt(() => open.file.edit(label, () => change(open.file.data)));

      if (is_done && open.file.revision == before)
      {
         say($"{label}: nothing to change");
      }

      return is_done;
   }

   /// <summary>Asks for a name; null when cancelled or empty.</summary>
   protected async Task<string?> ask_name(string title, string start = "")
   {
      string? name = (await host.ask_text(title, "Name:", start))?.Trim();
      return name is { Length: > 0 } ? name : null;
   }

   /// <summary>The document's label for messages: its file name.</summary>
   protected static string shown(Document document) => Path.GetFileName(document.path);
}
