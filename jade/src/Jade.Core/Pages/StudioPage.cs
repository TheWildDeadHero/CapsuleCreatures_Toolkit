using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>A page of the Studio: one part of the open game (its world, its scripts, ...).</summary>
public abstract class StudioPage : Panel
{
   /// <summary>The key of the project manifest that names the page's file, or <see cref="ProjectManifest.ITSELF"/>.
   /// </summary>
   public abstract string file_key { get; }

   /// <summary>The Studio the page is in, or null in a test of the page alone.</summary>
   public Studio? studio { get; internal set; }

   /// <summary>The open game's documents. A page opens its files through it, with itself as the owner.</summary>
   public Workspace workspace { get; internal set; } = new();

   /// <summary>The file the page has open, or null.</summary>
   public string? file { get; private set; }

   /// <summary>The documents the page holds.</summary>
   public abstract IReadOnlyList<Document> documents { get; }

   /// <summary>Whether the page has unsaved changes.</summary>
   public bool dirty => documents.Any(document => document.dirty);

   /// <summary>The document Undo works on now, or null.</summary>
   protected virtual Document? undo_document => documents.FirstOrDefault();

   /// <summary>What Save writes: the document in front, with those that share an undo step with it.</summary>
   internal virtual IReadOnlyList<Document> saved_now
   {
      get
      {
         return undo_document is not Document shown ? []
            : Document.unsaved_with(shown).Where(document => document.dirty).ToList();
      }
   }

   /// <summary>Lines about what is open, for a performance report.</summary>
   internal virtual IEnumerable<string> notes => [];

   /// <summary>What the status bar says once a game is open and the page is in front, or null.</summary>
   internal virtual string? greeting => null;

   /// <summary>What Undo would take back, or null.</summary>
   public virtual string? undo_label => undo_document?.undo_label;

   /// <summary>What Redo would apply again, or null.</summary>
   public virtual string? redo_label => undo_document?.redo_label;

   /// <summary>The page's own menus; the Studio adds File and Edit.</summary>
   public virtual IReadOnlyList<Menu> menus => [];

   /// <summary>Opens a file. When it throws, the page is closed.</summary>
   public void open(string path)
   {
      close();

      try
      {
         open_file(path);
         file = Path.GetFullPath(path);
      }
      catch
      {
         close();
         throw;
      }

      refresh();
   }

   /// <summary>Lets go of the file.</summary>
   public void close()
   {
      stop();
      close_file();
      workspace.release(this);
      file = null;
      refresh();
   }

   /// <summary>Saves the page's documents, and those that share an undo step with them.</summary>
   public virtual void save()
   {
      foreach (Document document in documents.Where(d => d.dirty).SelectMany(Document.unsaved_with).Distinct()
                                             .Where(d => d.dirty).ToList())
      {
         document.save();
      }
   }

   /// <summary>Takes the last change back.</summary>
   public virtual void undo() => undo_document?.undo();

   /// <summary>Applies the last change taken back again.</summary>
   public virtual void redo() => undo_document?.redo();

   /// <summary>A document changed, on this page or elsewhere.</summary>
   public virtual void documents_changed() => refresh();

   /// <summary>Opens the page's file through <see cref="workspace"/>.</summary>
   protected abstract void open_file(string path);

   /// <summary>Forgets the open file. Called without one too.</summary>
   protected abstract void close_file();
}

/// <summary>A panel on a tab of a page.</summary>
public abstract class PagePanel : Panel
{
   /// <summary>The document Undo works on while the panel is shown; null: the page's own.</summary>
   public virtual Document? undo_document => null;

   /// <summary>A document changed, here or elsewhere: drops what was derived from it.</summary>
   public virtual void documents_changed() => refresh();
}

/// <summary>A page whose panels are tabs.</summary>
public abstract class TabbedPage : StudioPage
{
   private readonly HashSet<PagePanel> connected = [];
   private string? shown_id;

   /// <summary>The panels, in the order of their tabs. May change while the page is open.</summary>
   public abstract IReadOnlyList<PagePanel> panels { get; }

   /// <summary>The panel shown.</summary>
   public PagePanel panel => panels.FirstOrDefault(p => p.id == shown_id) ?? panels[0];

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => panels;

   /// <inheritdoc/>
   protected override Document? undo_document => panel.undo_document ?? base.undo_document;

   /// <summary>Brings a tab to the front.</summary>
   public void show_panel(string id)
   {
      if (panel.id != id)
      {
         panel.stop();
         shown_id = id;
         panel.documents_changed();
      }

      refresh();
   }

   /// <inheritdoc/>
   public override Node view()
   {
      connect();
      return file is null
         ? closed_view()
         : new Tabs(panels.Select(p => new Tab(p.id, p.title)).ToList(), panel.id, show_panel,
                    new Embedded(panel) { key = panel.id, weight = 1 });
   }

   /// <inheritdoc/>
   public override void stop() => panel.stop();

   /// <inheritdoc/>
   public override void documents_changed()
   {
      panel.documents_changed();
      refresh();
   }

   /// <summary>What the page shows while no file is open.</summary>
   protected virtual Node closed_view() => new Label($"This game has no {title.ToLowerInvariant()} file.");

   /// <summary>Passes on what panels report, also of panels that joined later.</summary>
   private void connect()
   {
      foreach (PagePanel joined in panels.Where(connected.Add).ToList())
      {
         joined.host = host;
         joined.status += say;
      }
   }
}
