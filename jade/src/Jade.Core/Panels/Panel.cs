namespace Jade.Core.Panels;

/// <summary>What a file dialog offers.</summary>
/// <param name="title">The dialog's title.</param>
/// <param name="extensions">File name endings offered, such as ".json".</param>
public sealed record FileQuestion(string title, params IReadOnlyList<string> extensions)
{
   /// <summary>The folder it starts in, or null.</summary>
   public string? folder { get; init; }

   /// <summary>The name a new file starts with, or null.</summary>
   public string? name { get; init; }
}

/// <summary>What a panel asks of the window it is in. A test answers these itself.</summary>
public interface IPanelHost
{
   /// <summary>Shows a message.</summary>
   Task tell(string title, string message);

   /// <summary>Asks whether to go ahead.</summary>
   /// <param name="title">The dialog's title.</param>
   /// <param name="question">The question.</param>
   /// <param name="action">The label of the button that goes ahead.</param>
   Task<bool> confirm(string title, string question, string action);

   /// <summary>Asks what to do with unsaved changes.</summary>
   /// <param name="question">The question, with the files' names.</param>
   /// <returns>True: save them, false: drop them, null: go back.</returns>
   Task<bool?> ask_to_save(string question);

   /// <summary>Asks for a text; null when cancelled.</summary>
   Task<string?> ask_text(string title, string label, string start = "");

   /// <summary>Asks for one of some choices; null when cancelled.</summary>
   Task<int?> ask_choice(string title, string label, IReadOnlyList<string> choices, int start = 0);

   /// <summary>Shows a form.</summary>
   /// <param name="title">The dialog's title.</param>
   /// <param name="form">The form; it is shown again after each of its <see cref="Panel.changed"/> events.</param>
   /// <param name="action">The label of the button that accepts it.</param>
   /// <param name="can_accept">Whether it can be accepted now, or null for always.</param>
   /// <returns>Whether it was accepted.</returns>
   Task<bool> show_form(string title, Panel form, string action, Func<bool>? can_accept = null);

   /// <summary>Asks for a file to open; null when cancelled.</summary>
   Task<string?> open_file(FileQuestion question);

   /// <summary>Asks for several files to open; empty when cancelled.</summary>
   Task<IReadOnlyList<string>> open_files(FileQuestion question);

   /// <summary>Asks where to save a file; null when cancelled.</summary>
   Task<string?> save_file(FileQuestion question);

   /// <summary>Asks for a folder; null when cancelled.</summary>
   Task<string?> open_folder(string title);

   /// <summary>Calls an action again and again on the user interface's thread until the result is disposed.</summary>
   IDisposable repeat(TimeSpan interval, Action tick);

   /// <summary>
   /// Runs work on another thread and continues with its result on the user interface's thread. The work must not
   /// touch documents: give it copies.
   /// </summary>
   Task<T> background<T>(Func<T> work);

   /// <summary>Plays a WAV file; disposing the result stops it.</summary>
   IDisposable play_sound(string wav_path);

   /// <summary>Puts a text on the clipboard.</summary>
   void copy_text(string text);

   /// <summary>Opens a file, folder or web address with the system's program for it.</summary>
   void open_outside(string target);
}

/// <summary>
/// A part of a page: its state, what it shows and what its controls do, without a window. The application calls
/// <see cref="view"/> again after each <see cref="changed"/>.
/// </summary>
public abstract class Panel
{
   /// <summary>Raised when what the panel shows may have changed.</summary>
   public event Action? changed;

   /// <summary>Raised with a line for the status bar.</summary>
   public event Action<string>? status;

   /// <summary>The panel's name in the program ("tileset").</summary>
   public abstract string id { get; }

   /// <summary>The panel's name for the user ("Tileset").</summary>
   public abstract string title { get; }

   /// <summary>The window the panel is in; set before the panel is shown. Panels inside this one get it too.</summary>
   public IPanelHost host
   {
      get;
      set
      {
         field = value;

         foreach (Panel inner in inner_panels)
         {
            inner.host = value;
         }
      }
   } = new SilentHost();

   /// <summary>The panels this one shows inside itself.</summary>
   protected virtual IEnumerable<Panel> inner_panels => [];

   /// <summary>What the panel shows now.</summary>
   public abstract Node view();

   /// <summary>Called when the panel is hidden or its window closes: stops timers and sounds.</summary>
   public virtual void stop()
   {
   }

   /// <summary>Shows the panel again.</summary>
   public void refresh() => changed?.Invoke();

   /// <summary>Shows a line in the status bar.</summary>
   protected void say(string message) => status?.Invoke(message);

   /// <summary>Runs a change; a refusal becomes a line in the status bar. The panel is shown again either way.</summary>
   /// <returns>Whether it went through.</returns>
   protected bool attempt(Action change)
   {
      try
      {
         change();
         refresh();
         return true;
      }
      catch (Exception e) when (e is Documents.DocumentError or Compilers.ManifestError or IOException or
                                     UnauthorizedAccessException or System.Text.Json.JsonException)
      {
         // Refreshed first, so a field shows the value that stayed and the reason is not overwritten.
         refresh();
         say(e.Message);
         return false;
      }
   }

   /// <summary>Runs a change that asks something first; a refusal becomes a line in the status bar.</summary>
   protected async void attempt(Func<Task> change)
   {
      try
      {
         await change();
         refresh();
      }
      catch (Exception e) when (e is Documents.DocumentError or Compilers.ManifestError or IOException or
                                     UnauthorizedAccessException or System.Text.Json.JsonException)
      {
         refresh();
         say(e.Message);
      }
   }
}

/// <summary>A panel made of a function, for small forms in dialogs.</summary>
/// <param name="build">Gives what it shows; it gets the panel, to show itself again after a change.</param>
public sealed class FormPanel(Func<FormPanel, Node> build) : Panel
{
   /// <inheritdoc/>
   public override string id => "form";

   /// <inheritdoc/>
   public override string title => "";

   /// <inheritdoc/>
   public override Node view() => build(this);
}
