using System.Text.Json;
using Jade.Core.Assets.Tables;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Text;

namespace Jade.Core.Assets.Editors;

/// <summary>An open asset manifest with the text tables and fonts its panels edit, and the game's text settings.
/// </summary>
/// <param name="manifest">The manifest.</param>
/// <param name="workspace">Where its files are shared with other pages.</param>
/// <param name="owner">Who holds the files.</param>
public sealed class AssetSession(Document manifest, Workspace workspace, object owner)
{
   private readonly OrderedDictionary<string, Document> open_tables = [];
   private readonly OrderedDictionary<string, Document> open_fonts = [];
   private readonly List<Document> other_documents = [];
   private GameText? found_text;
   private PageFont? found_font;

   /// <summary>The manifest.</summary>
   public Document manifest { get; } = manifest;

   /// <summary>The tables open so far, by path.</summary>
   public IReadOnlyDictionary<string, Document> tables => open_tables;

   /// <summary>The documents open besides the manifest.</summary>
   public IEnumerable<Document> documents => open_tables.Values.Concat(open_fonts.Values).Concat(other_documents);

   /// <summary>Why the game's text settings are not known, or null.</summary>
   public string? text_problem { get; private set; }

   /// <summary>The game's code page, placeholders and fonts.</summary>
   public GameText text => found_text ??= find_text();

   /// <summary>The 8 x 8 font the game's screens show.</summary>
   public PageFont font => found_font ??= GameText.page_font(manifest.path);

   /// <summary>The texts' settings are read again: a file they come from changed.</summary>
   public void forget_text() => (found_text, found_font) = (null, null);

   /// <summary>Opens a text table.</summary>
   public Document table(string path) => open(open_tables, path, AssetExpansion.TABLE_SCHEMA);

   /// <summary>Opens a proportional font; from then on texts are measured with what the editor has.</summary>
   public Document font_file(string path)
   {
      Document opened = open(open_fonts, path, FontCompiler.SCHEMA);
      text.open_fonts[PathText.real(path)] = opened;
      return opened;
   }

   /// <summary>Opens a file that belongs to no manifest, such as affine animations.</summary>
   public Document other_file(string path, string schema)
   {
      Document opened = workspace.open(path, schema, owner);
      hold(opened);
      return opened;
   }

   /// <summary>Goes on with a new file's document once it is saved.</summary>
   /// <exception cref="DocumentError">Its file is open already.</exception>
   public void add_saved(Document document)
   {
      if (workspace.adopt(document, owner) != document)
      {
         throw new DocumentError($"{Path.GetFileName(document.path)} is open already");
      }

      hold(document);
   }

   /// <summary>The fonts the manifest and its tables name.</summary>
   public List<(string label, string path)> fonts() => AssetTables.fonts(manifest);

   private void hold(Document document)
   {
      if (!other_documents.Contains(document))
      {
         other_documents.Add(document);
      }
   }

   private Document open(OrderedDictionary<string, Document> opened, string path, string schema)
   {
      string full = PathText.real(path);

      if (opened.TryGetValue(full, out Document? document))
      {
         return document;
      }

      try
      {
         return opened[full] = workspace.open(full, schema, owner, Document.open_keeping_layout);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new DocumentError($"cannot read {path}: {FileProblems.reason(e, full)}");
      }
   }

   private GameText find_text()
   {
      GameText found;

      try
      {
         found = GameText.for_manifest(manifest.path);
         text_problem = null;
      }
      catch (DocumentError e)
      {
         text_problem = e.Message;
         found = new GameText(CodePage.DEFAULT);
      }

      foreach ((string path, Document font) in open_fonts)
      {
         found.open_fonts[path] = font;
      }

      return found;
   }
}
