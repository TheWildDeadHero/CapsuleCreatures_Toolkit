using Agate.App.Controls;
using Agate.App.Native;
using Jade.Core.Panels;

namespace Agate.App.Panels;

/// <summary>Answers what panels ask with the system's dialogs. Each answer is there when the call returns.</summary>
internal sealed unsafe class WindowHost : IPanelHost
{
   private const int FORM_WIDTH = 440;

   /// <summary>Counts the sounds started: only the last one can still be playing.</summary>
   private int sounds;

   private readonly WavPlayer player = new();

   /// <inheritdoc/>
   public Task tell(string title, string message)
   {
      Dialogs.tell(title, message);
      return Task.CompletedTask;
   }

   /// <inheritdoc/>
   public Task<bool> confirm(string title, string question, string action)
   {
      return Task.FromResult(Dialogs.confirm(title, question, action));
   }

   /// <inheritdoc/>
   public Task<bool?> ask_to_save(string question) => Task.FromResult(Dialogs.ask_to_save(question));

   /// <inheritdoc/>
   public Task<string?> ask_text(string title, string label, string start = "")
   {
      return Task.FromResult(Dialogs.ask_text(title, label, start));
   }

   /// <inheritdoc/>
   public Task<int?> ask_choice(string title, string label, IReadOnlyList<string> choices, int start = 0)
   {
      return Task.FromResult(Dialogs.ask_choice(title, label, choices, start));
   }

   /// <inheritdoc/>
   public Task<bool> show_form(string title, Panel form, string action, Func<bool>? can_accept = null)
   {
      form.host = this;
      using DialogWindow dialog = new(Dialogs.top_window, title, FORM_WIDTH, "", action);
      PanelView view = new(dialog, form);

      void fit()
      {
         dialog.can_accept = can_accept?.Invoke() != false;
         dialog.resize(view.wanted_height(FORM_WIDTH - Metrics.MARGIN - Metrics.MARGIN));
      }

      dialog.set_content(view, view.wanted_height(FORM_WIDTH - Metrics.MARGIN - Metrics.MARGIN));
      view.updated += fit;
      fit();
      bool is_accepted = dialog.run();
      view.let_go();
      form.stop();
      return Task.FromResult(is_accepted);
   }

   /// <inheritdoc/>
   public Task<string?> open_file(FileQuestion question)
   {
      return Task.FromResult(Dialogs.ask_files(question, false).FirstOrDefault());
   }

   /// <inheritdoc/>
   public Task<IReadOnlyList<string>> open_files(FileQuestion question)
   {
      return Task.FromResult(Dialogs.ask_files(question, true));
   }

   /// <inheritdoc/>
   public Task<string?> save_file(FileQuestion question) => Task.FromResult(Dialogs.ask_new_file(question));

   /// <inheritdoc/>
   public Task<string?> open_folder(string title) => Task.FromResult(Dialogs.ask_folder(title));

   /// <inheritdoc/>
   public IDisposable repeat(TimeSpan interval, Action tick)
   {
      nint timer = MessageLoop.start_timer(interval, tick);
      return new Ending(() => MessageLoop.stop_timer(timer));
   }

   /// <inheritdoc/>
   public Task<T> background<T>(Func<T> work) => Worker.run(work);

   /// <inheritdoc/>
   public IDisposable play_sound(string wav_path)
   {
      int sound = ++sounds;
      player.play(wav_path);
      return new Ending(() =>
      {
         if (sound == sounds)
         {
            player.stop();
         }
      });
   }

   /// <inheritdoc/>
   public void copy_text(string text)
   {
      if (Win32.OpenClipboard(MainWindow.current?.handle ?? 0) == 0)
      {
         return;
      }

      Win32.EmptyClipboard();
      string lines = text.Replace("\r\n", "\n").Replace("\n", "\r\n");
      nint memory = Win32.GlobalAlloc(SystemCode.MOVEABLE, (nuint)((lines.Length + 1) * sizeof(char)));
      Span<char> room = new(Win32.GlobalLock(memory), lines.Length + 1);
      lines.CopyTo(room);
      room[^1] = '\0';
      Win32.GlobalUnlock(memory);

      // From here on the memory is the clipboard's.
      Win32.SetClipboardData(SystemCode.CLIPBOARD_TEXT, memory);
      Win32.CloseClipboard();
   }

   /// <inheritdoc/>
   public void open_outside(string target)
   {
      Win32.ShellExecuteW(MainWindow.current?.handle ?? 0, null, target, null, null, ShowMode.SHOW);
   }
}
