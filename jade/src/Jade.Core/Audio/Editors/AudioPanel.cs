using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>A panel of the Audio page.</summary>
public abstract class AudioPanel(AudioPage page) : PagePanel
{
   /// <summary>The width a list beside its details starts with.</summary>
   protected const double LIST_WIDTH = 230;

   /// <summary>The page.</summary>
   protected AudioPage page { get; } = page;

   /// <summary>The open manifest.</summary>
   protected Document document => page.document ?? throw new DocumentError("no audio manifest is open");

   /// <summary>The names of the players.</summary>
   protected List<string> players => [.. SoundTable.players(document).Select(p => PythonValues.text_of(p.get("name")))];

   /// <inheritdoc/>
   public sealed override Node view()
   {
      if (page.document is null)
      {
         return new Column();
      }

      try
      {
         return content();
      }
      catch (Exception e) when (e is DocumentError or ManifestError)
      {
         // A manifest written by hand can hold something the panel can't show.
         return new Label(e.Message, TextStyle.Error);
      }
   }

   /// <summary>Forgets what belongs to the manifest that was open before.</summary>
   public virtual void manifest_opened() => stop();

   /// <summary>What the panel shows while a manifest is open.</summary>
   protected abstract Node content();

   /// <summary>Sets a field if it has another value now; a refusal goes to the status bar.</summary>
   protected void put(object? now, object? value, Action change)
   {
      if (!JsonValues.same(now, value))
      {
         attempt(change);
      }
   }

   /// <summary>A list of names with the chosen one, which stays in the list while it exists.</summary>
   protected static EntryList names(string key, IEnumerable<string> found, string? selected, Action<string> select)
   {
      return new EntryList([.. found.Select(name => new ListEntry(name, name))], selected, select)
      {
         key = key, weight = 1,
      };
   }

   /// <summary>A whole number's field.</summary>
   protected static NumberField number(string? label, long value, long lowest, long highest, Action<int> commit)
   {
      return new NumberField(label, value, lowest, highest, given => commit((int)given));
   }

   /// <summary>A box of text to read.</summary>
   protected static TextField report(string key, string text)
   {
      const int LINES = 6;
      return new TextField(null, text, _ => { }) { key = key, lines = LINES, mono = true, read_only = true,
                                                  weight = 1 };
   }
}
