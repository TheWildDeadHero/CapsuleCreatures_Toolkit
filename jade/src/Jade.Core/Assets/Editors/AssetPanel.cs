using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>A panel of the Assets page.</summary>
public abstract class AssetPanel(AssetsPage page) : PagePanel
{
   /// <summary>The page.</summary>
   protected AssetsPage page { get; } = page;

   /// <summary>The open manifest with its files.</summary>
   protected AssetSession session => page.session ?? throw new DocumentError("no asset manifest is open");

   /// <summary>The open manifest.</summary>
   protected Document manifest => session.manifest;

   /// <inheritdoc/>
   public sealed override Node view() => page.session is null ? new Column() : content();

   /// <summary>What the panel shows while a manifest is open.</summary>
   protected abstract Node content();

   /// <summary>Changes the manifest; a refusal goes to the status bar.</summary>
   /// <returns>Whether it was changed.</returns>
   protected bool edit(string label, Action change) => attempt(() => manifest.edit(label, change));

   /// <summary>Asks for a text that is not empty.</summary>
   protected async Task<string?> ask_name(string title, string label, string start = "")
   {
      return (await host.ask_text(title, label, start))?.Trim() is { Length: > 0 } given ? given : null;
   }

   /// <summary>The style of a line that may be an error.</summary>
   protected static TextStyle style_of(bool is_error) => is_error ? TextStyle.Error : TextStyle.Normal;

   /// <summary>Says why a preview has no letters, or null when the engine with its font is there.</summary>
   protected static Label? missing_font()
   {
      return EngineFolder.path is not null ? null
         : new Label($"The letters need the engine's font: set {EngineFolder.VARIABLE} to the engine's folder.",
                     TextStyle.Warning);
   }

   /// <summary>A picture at a zoom.</summary>
   protected static Canvas show(PixelImage picture, double zoom, object revision, string? key = null)
   {
      return new Canvas(picture.w, picture.h, revision, () => picture) { zoom = zoom, key = key };
   }
}
