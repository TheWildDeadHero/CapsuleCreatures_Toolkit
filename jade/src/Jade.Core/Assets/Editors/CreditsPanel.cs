using Jade.Core.Assets.Texts;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>The credits: pages of a heading and names, imported from and exported to text files.</summary>
public sealed class CreditsPanel(AssetsPage page) : AssetPanel(page)
{
   private const int ZOOM = 2;
   private const int LIST_WEIGHT = 3;
   private const int FIELDS_WEIGHT = 4;

   private string prefix = CreditsText.PREFIX;
   private int place;

   /// <inheritdoc/>
   public override string id => "credits";

   /// <inheritdoc/>
   public override string title => "Credits";

   private List<CreditsPage> pages => CreditsText.pages_of(manifest, prefix);

   /// <inheritdoc/>
   protected override Node content()
   {
      List<CreditsPage> all = pages;
      place = Math.Clamp(place, 0, Math.Max(0, all.Count - 1));
      CreditsPage? shown = all.ElementAtOrDefault(place);
      return new Split(true, list_view(all), fields(shown),
                       shown is null ? new Label("") { weight = FIELDS_WEIGHT }
                          : show(ScreenPicture.credits_page(shown.heading, shown.names), ZOOM, shown, "preview") with
                          {
                             weight = FIELDS_WEIGHT,
                          });
   }

   private Column list_view(List<CreditsPage> all)
   {
      List<ListEntry> entries = all.Select((page, i) => new ListEntry(
         $"{i}", $"{i + 1:00}  {(page.heading.Length > 0 ? page.heading : "(no heading)")}")).ToList();
      return new Column(
         new TextField("Key prefix", prefix, text =>
         {
            prefix = text.Trim().ToUpperInvariant() is { Length: > 0 } given ? given : CreditsText.PREFIX;
            refresh();
         }),
         new EntryList(entries, $"{place}", chosen =>
         {
            place = int.Parse(chosen);
            refresh();
         }) { key = "pages", weight = 1 },
         new Row(new Button("Add page", add_page), new Button("Remove", remove_page),
                 new Button("Up", () => move_page(-1)), new Button("Down", () => move_page(1))) { wraps = true },
         new Row(new Button("Import .txt...", () => attempt(import_text))
         {
            tip = "Pages separated by blank lines; first line of each is the heading",
         }, new Button("Export .txt...", () => attempt(export_text))) { wraps = true }) { weight = LIST_WEIGHT };
   }

   private Column fields(CreditsPage? shown)
   {
      int at = place;
      List<string> messages = shown is null ? [] :
      [
         .. TextChecks.check(shown.heading, rows: 1).Select(m => $"heading: {m}"),
         .. TextChecks.check(shown.names, rows: CreditsText.NAMES_ROWS).Select(m => $"names: {m}"),
      ];
      string said = shown is null ? "No pages. Add one or import a text file."
         : messages.Count > 0 ? string.Join('\n', messages) : "Fits.";
      return new Column(
         new TextField("Heading", shown?.heading ?? "", text => set_page(at, page => page with { heading = text }))
         {
            key = $"heading {at}", enabled = shown is not null,
         },
         new TextField("Names", shown?.names ?? "", text => set_page(at, page => page with { names = text }))
         {
            key = $"names {at}", enabled = shown is not null, lines = CreditsText.NAMES_ROWS + CreditsText.NAMES_ROWS,
         },
         new Label(said, style_of(messages.Any(m => m.Contains(TextChecks.ERROR)))) { key = "checks" },
         new Label("Page n is the text pair numbered n; the credits sequence decides how many pages it shows."),
         missing_font())
      {
         weight = FIELDS_WEIGHT,
      };
   }

   private bool set_pages(string label, List<CreditsPage> changed)
   {
      return edit(label, () => CreditsText.set_pages(manifest, changed, prefix));
   }

   private void set_page(int at, Func<CreditsPage, CreditsPage> change)
   {
      List<CreditsPage> all = pages;

      if (at < all.Count && change(all[at]) is CreditsPage changed && changed != all[at])
      {
         all[at] = changed;
         set_pages("Edit credits", all);
      }
   }

   private void rearrange(string label, Action<List<CreditsPage>> change, int next)
   {
      List<CreditsPage> all = pages;
      change(all);

      if (set_pages(label, all))
      {
         place = Math.Max(0, next);
         refresh();
      }
   }

   private void add_page()
   {
      int at = pages.Count > 0 ? place + 1 : 0;
      rearrange("Add credits page", all => all.Insert(at, new CreditsPage("HEADING", "Name")), at);
   }

   private void remove_page()
   {
      if (pages.Count > 0)
      {
         rearrange("Remove credits page", all => all.RemoveAt(place), Math.Min(place, pages.Count - 1 - 1));
      }
   }

   private void move_page(int delta)
   {
      int next = place + delta;

      if (next >= 0 && next < pages.Count)
      {
         rearrange("Move credits page", all => (all[place], all[next]) = (all[next], all[place]), next);
      }
   }

   private async Task import_text()
   {
      if (await host.open_file(new FileQuestion("Import credits", ".txt")) is not string path)
      {
         return;
      }

      try
      {
         List<CreditsPage> read = CreditsText.parse(File.ReadAllText(path));
         rearrange("Import credits", all =>
         {
            all.Clear();
            all.AddRange(read);
         }, 0);
         say($"{read.Count} pages imported");
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         await host.tell("Import credits", e.Message);
      }
   }

   private async Task export_text()
   {
      if (await host.save_file(new FileQuestion("Export credits", ".txt") { name = "credits.txt" }) is not string path)
      {
         return;
      }

      try
      {
         File.WriteAllText(path, CreditsText.format(pages));
         say($"Wrote {path}");
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         await host.tell("Export credits", e.Message);
      }
   }
}
