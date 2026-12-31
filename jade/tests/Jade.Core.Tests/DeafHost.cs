using Jade.Core.Panels;

namespace Jade.Core.Tests;

/// <summary>A window on a computer without a sound device.</summary>
internal sealed class DeafHost(IPanelHost inner) : IPanelHost
{
   public Task tell(string title, string message) => inner.tell(title, message);

   public Task<bool> confirm(string title, string question, string action) => inner.confirm(title, question, action);

   public Task<bool?> ask_to_save(string question) => inner.ask_to_save(question);

   public Task<string?> ask_text(string title, string label, string start) => inner.ask_text(title, label, start);

   public Task<int?> ask_choice(string title, string label, IReadOnlyList<string> choices, int start)
   {
      return inner.ask_choice(title, label, choices, start);
   }

   public Task<bool> show_form(string title, Panel form, string action, Func<bool>? can_accept)
   {
      return inner.show_form(title, form, action, can_accept);
   }

   public Task<string?> open_file(FileQuestion question) => inner.open_file(question);

   public Task<IReadOnlyList<string>> open_files(FileQuestion question) => inner.open_files(question);

   public Task<string?> save_file(FileQuestion question) => inner.save_file(question);

   public Task<string?> open_folder(string title) => inner.open_folder(title);

   public IDisposable repeat(TimeSpan interval, Action tick) => inner.repeat(interval, tick);

   public Task<T> background<T>(Func<T> work) => inner.background(work);

   public IDisposable play_sound(string wav_path) => throw new IOException("there is no sound device");

   public void copy_text(string text) => inner.copy_text(text);

   public void open_outside(string target) => inner.open_outside(target);
}
