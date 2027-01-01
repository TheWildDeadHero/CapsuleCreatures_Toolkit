using Jade.Core.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Cli.Probes;

/// <summary>Walks through the battle page: every panel, every tab in it and every entry of its lists.</summary>
internal static class BattlePageProbe
{
   private const int MOST_ENTRIES = 12;

   /// <summary>Adds it.</summary>
   public static void add(ProbeTable table) => table.add("battle.page", request => walk(request));

   private static JsonObject walk(JsonObject request)
   {
      BattlePage page = new() { host = new SilentHost() };
      page.open(request.text("path")!);
      JsonObject found = [];
      string? wanted = request.text("panel");

      foreach (PagePanel panel in page.panels.Where(one => wanted is null || one.id == wanted))
      {
         panel.host = page.host;
         JsonArray views = [];

         try
         {
            show(panel, "", views, 0);
         }
         catch (Exception error) when (error is not OutOfMemoryException)
         {
            views.Add($"FAILED: {error}");
         }

         found[panel.id] = views;
      }

      found["dirty"] = new JsonArray(page.documents.Where(one => one.dirty).Select(one => Path.GetFileName(one.path)));
      return found;
   }

   private static void show(PagePanel panel, string path, JsonArray views, int depth)
   {
      const int DEEPEST = 2;
      Node view = panel.view();
      views.Add($"{path}\n{view.describe()}");

      if (depth == DEEPEST)
      {
         return;
      }

      if (view.all().OfType<Tabs>().FirstOrDefault() is Tabs tabs && !path.Contains("tab ", StringComparison.Ordinal))
      {
         foreach (Tab tab in tabs.tabs)
         {
            panel.view().all().OfType<Tabs>().First().select(tab.id);
            show(panel, $"{path}/tab {tab.id}", views, depth + 1);
         }

         return;
      }

      if (view.all().OfType<EntryList>().FirstOrDefault() is EntryList list)
      {
         foreach (ListEntry entry in leaves(list.entries).Take(MOST_ENTRIES))
         {
            pick(panel, 0, entry);
            views.Add($"{path}/entry {entry.id}\n{panel.view().describe()}");
            walk_other_lists(panel, $"{path}/entry {entry.id}", views);
         }
      }
   }

   private static void walk_other_lists(PagePanel panel, string path, JsonArray views)
   {
      for (int i = 1; i < panel.view().all().OfType<EntryList>().Count(); i++)
      {
         foreach (ListEntry entry in leaves(panel.view().all().OfType<EntryList>().ElementAt(i).entries)
                     .Take(MOST_ENTRIES))
         {
            pick(panel, i, entry);
            views.Add($"{path}/list {i} {entry.id}\n{panel.view().describe()}");
         }
      }
   }

   private static void pick(PagePanel panel, int list, ListEntry entry)
   {
      panel.view().all().OfType<EntryList>().ElementAtOrDefault(list)?.select(entry.id);
   }

   private static IEnumerable<ListEntry> leaves(IEnumerable<ListEntry> entries)
   {
      return entries.SelectMany(one => leaves(one.entries).Prepend(one)).Where(one => one.selectable);
   }
}
