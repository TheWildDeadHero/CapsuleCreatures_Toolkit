using System.Diagnostics;
using Jade.App.Controls;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Panel = Jade.Core.Panels.Panel;
using Microsoft.Windows.Storage.Pickers;
using Windows.ApplicationModel.DataTransfer;
using Windows.Media.Devices;

namespace Jade.App.Panels;

/// <summary>Answers what panels ask with the system's dialogs.</summary>
internal sealed class WindowHost(Window window, UIElement root) : IPanelHost
{
   private const double FORM_WIDTH = 480;
   private readonly Dialogs dialogs = new(root);

   /// <inheritdoc/>
   public Task tell(string title, string message) => dialogs.tell(title, message);

   /// <inheritdoc/>
   public Task<bool> confirm(string title, string question, string action) => dialogs.confirm(title, question, action);

   /// <inheritdoc/>
   public Task<bool?> ask_to_save(string question) => dialogs.ask_to_save(question);

   /// <inheritdoc/>
   public Task<string?> ask_text(string title, string label, string start = "") =>
      dialogs.ask_name(title, label, start);

   /// <inheritdoc/>
   public Task<int?> ask_choice(string title, string label, IReadOnlyList<string> choices, int start = 0) =>
      dialogs.ask_choice(title, label, choices, start);

   /// <inheritdoc/>
   public Task<bool> show_form(string title, Panel form, string action, Func<bool>? can_accept = null)
   {
      form.host = this;
      PanelView view = new(form) { MinWidth = FORM_WIDTH };
      return dialogs.show_form(title, view, action, form, can_accept);
   }

   /// <inheritdoc/>
   public async Task<string?> open_file(FileQuestion question)
   {
      return (await open_picker(question).PickSingleFileAsync())?.Path;
   }

   /// <inheritdoc/>
   public async Task<IReadOnlyList<string>> open_files(FileQuestion question)
   {
      return (await open_picker(question).PickMultipleFilesAsync()).Select(file => file.Path).ToList();
   }

   /// <inheritdoc/>
   public async Task<string?> save_file(FileQuestion question)
   {
      FileSavePicker picker = new(window.AppWindow.Id) { SuggestedFileName = question.name ?? "" };

      foreach (string extension in question.extensions)
      {
         picker.FileTypeChoices.Add(extension, new[] { extension });
      }

      if (question.folder is not null)
      {
         picker.SuggestedFolder = question.folder;
      }

      return (await picker.PickSaveFileAsync())?.Path;
   }

   /// <inheritdoc/>
   public async Task<string?> open_folder(string title)
   {
      return (await new FolderPicker(window.AppWindow.Id).PickSingleFolderAsync())?.Path;
   }

   /// <inheritdoc/>
   public IDisposable repeat(TimeSpan interval, Action tick)
   {
      DispatcherTimer timer = new() { Interval = interval };
      timer.Tick += (_, _) => tick();
      timer.Start();
      return new Ending(timer.Stop);
   }

   /// <inheritdoc/>
   public Task<T> background<T>(Func<T> work)
   {
      TaskCompletionSource<T> done = new();
      new Thread(() =>
      {
         try
         {
            done.SetResult(work());
         }
         catch (Exception e)
         {
            done.SetException(e);
         }
      }) { IsBackground = true }.Start();
      return done.Task;
   }

   /// <inheritdoc/>
   /// <exception cref="IOException">There is no sound device, or the system can't play the file.</exception>
   public IDisposable play_sound(string wav_path)
   {
      if (string.IsNullOrEmpty(MediaDevice.GetDefaultAudioRenderId(AudioDeviceRole.Default)))
      {
         throw new IOException("there is no sound device");
      }

      // The player gets the sound itself, not the file: the next render can write the file while this one plays.
      return new SoundOutput(File.ReadAllBytes(wav_path));
   }

   /// <inheritdoc/>
   public void copy_text(string text)
   {
      DataPackage package = new();
      package.SetText(text);
      Clipboard.SetContent(package);
   }

   /// <inheritdoc/>
   public void open_outside(string target)
   {
      using Process? started = Process.Start(new ProcessStartInfo(target) { UseShellExecute = true });
   }

   private FileOpenPicker open_picker(FileQuestion question)
   {
      FileOpenPicker picker = new(window.AppWindow.Id);

      foreach (string extension in question.extensions)
      {
         picker.FileTypeFilter.Add(extension);
      }

      if (question.folder is not null)
      {
         picker.SuggestedFolder = question.folder;
      }

      return picker;
   }
}
