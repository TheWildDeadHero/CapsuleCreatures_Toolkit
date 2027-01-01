using Jade.Core.Games;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Games;

/// <summary>Shows any JSON file as a tree, to look at.</summary>
/// <param name="close">Goes back to the page.</param>
internal sealed class JsonFilePanel(Action close) : Panel
{
   private const char STEP = '/';

   /// <summary>The places opened: the numbers of the entries down to each.</summary>
   private readonly HashSet<string> opened = [];

   public override string id => "json_file";

   public override string title => "Data view (read-only)";

   /// <summary>The file shown, or null.</summary>
   public JsonFile? file { get; private set; }

   /// <summary>Asks for a file and shows it.</summary>
   /// <param name="window">The window to ask in.</param>
   /// <returns>Whether a file is shown now.</returns>
   public async Task<bool> choose(IPanelHost window)
   {
      return await window.open_file(new FileQuestion("Open data file (read-only)", ".json")) is string path
         ? await show(path, window) : file is not null;
   }

   /// <summary>Shows a file.</summary>
   /// <param name="path">The file.</param>
   /// <param name="window">The window to say in what is wrong with it.</param>
   /// <returns>Whether a file is shown now.</returns>
   public async Task<bool> show(string path, IPanelHost window)
   {
      try
      {
         file = JsonFile.open(path);
         opened.Clear();
         refresh();
      }
      catch (Documents.DocumentError e)
      {
         await window.tell("Open data file", e.Message);
      }

      return file is not null;
   }

   public override Node view()
   {
      return new Column(
         new Row(new Label(file?.banner ?? "No file") { weight = 1 },
                 new Button("Open...", () => attempt(() => (Task)choose(host))), new Button("Close", close)),
         new EntryList(file is null ? [] : entries(file.data, ""), null, toggle) { key = "values", weight = 1 });
   }

   private List<ListEntry> entries(object? value, string place)
   {
      return JsonFile.inside(value).Select((entry, i) =>
      {
         string here = $"{place}{STEP}{i}";
         bool can_open = JsonFile.opens(entry.value);
         bool is_open = can_open && opened.Contains(here);
         return new ListEntry(here, can_open ? $"{(is_open ? '▾' : '▸')} {entry.name}" : entry.name)
         {
            detail = JsonFile.summary(entry.value), entries = is_open ? entries(entry.value, here) : [],
         };
      }).ToList();
   }

   private void toggle(string place)
   {
      if (!opened.Remove(place))
      {
         opened.Add(place);
      }

      refresh();
   }
}
