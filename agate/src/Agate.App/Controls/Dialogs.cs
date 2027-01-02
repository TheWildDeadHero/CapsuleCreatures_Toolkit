using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Panels;

namespace Agate.App.Controls;

/// <summary>The questions the editor asks. Each one waits for the answer.</summary>
internal static unsafe class Dialogs
{
   private const int WIDTH = 340;

   /// <summary>Characters the system may write for chosen files.</summary>
   private const int LONGEST_PATH = 32768;

   /// <summary>The colors the user mixed in the color dialog, kept while the program runs.</summary>
   private static readonly uint[] custom_colors = new uint[CUSTOM_COLORS];
   private const int CUSTOM_COLORS = 16;

   /// <summary>The window a dialog lies over: the dialog opened last, or the main window.</summary>
   public static nint top_window => DialogWindow.open_dialog?.handle ?? MainWindow.current?.handle ?? 0;

   /// <summary>Shows a message.</summary>
   public static void tell(string title, string message)
   {
      using KeyboardPlace keyboard = KeyboardPlace.keep();
      Win32.MessageBoxW(top_window, message, title, DialogCode.ICON_INFORMATION);
   }

   /// <summary>Asks whether to go ahead.</summary>
   /// <param name="title">The dialog's title.</param>
   /// <param name="question">The question.</param>
   /// <param name="action">The label of the button that goes ahead.</param>
   public static bool confirm(string title, string question, string action = "OK")
   {
      using DialogWindow dialog = new(top_window, title, WIDTH, question, action);
      return dialog.run();
   }

   /// <summary>Asks what to do with unsaved changes.</summary>
   /// <returns>True: save, false: discard, null: cancel.</returns>
   public static bool? ask_to_save(string question)
   {
      using KeyboardPlace keyboard = KeyboardPlace.keep();
      return Win32.MessageBoxW(top_window, $"{question}\n\nSave the changes?", "Unsaved changes",
                               DialogCode.YES_NO_CANCEL | DialogCode.ICON_WARNING) switch
      {
         DialogCode.YES => true,
         DialogCode.NO => false,
         _ => null,
      };
   }

   /// <summary>Asks for a text; null when cancelled.</summary>
   public static string? ask_text(string title, string label, string start = "")
   {
      using DialogWindow dialog = new(top_window, title, WIDTH, label);
      TextBox box = new(dialog, start);
      dialog.set_content(box, Metrics.ROW);
      box.select_all();
      return dialog.run() ? box.text : null;
   }

   /// <summary>Asks for a name; null when cancelled or empty.</summary>
   public static string? ask_name(string title, string label, string start = "")
   {
      return ask_text(title, label, start)?.Trim() is { Length: > 0 } name ? name : null;
   }

   /// <summary>Asks for one of some choices; null when cancelled.</summary>
   public static int? ask_choice(string title, string label, IReadOnlyList<string> choices, int start = 0)
   {
      using DialogWindow dialog = new(top_window, title, WIDTH, label);
      ComboBox box = new(dialog, choices) { selected = start };
      dialog.set_content(box, Metrics.ROW);
      return dialog.run() && box.selected >= 0 ? box.selected : null;
   }

   /// <summary>Asks for any number of some names; null when cancelled.</summary>
   public static List<string>? ask_names(string title, string label, IReadOnlyList<string> names,
                                         IReadOnlyCollection<string> ticked)
   {
      const int LIST_HEIGHT = 240;
      using DialogWindow dialog = new(top_window, title, WIDTH, label);
      CheckList list = new(dialog);
      list.show(names.Select(n => (n, ticked.Contains(n))).ToList(), 0);
      dialog.set_content(list, LIST_HEIGHT);
      return dialog.run() ? names.Where((_, i) => list.is_ticked(i)).ToList() : null;
   }

   /// <summary>Asks for a color; null when cancelled.</summary>
   public static Rgba? ask_color(Rgba start)
   {
      using KeyboardPlace keyboard = KeyboardPlace.keep();
      fixed (uint* mixed = custom_colors)
      {
         ColorDialog dialog = new()
         {
            size = (uint)sizeof(ColorDialog),
            owner = top_window,
            color = to_system(start),
            custom_colors = mixed,
            flags = DialogCode.COLOR_START | DialogCode.COLOR_FULL,
         };
         return Win32.ChooseColorW(ref dialog) != 0 ? from_system(dialog.color) : null;
      }
   }

   /// <summary>Asks for files to open; empty when cancelled.</summary>
   public static IReadOnlyList<string> ask_files(FileQuestion question, bool can_be_several)
   {
      const uint FLAGS = DialogCode.FILE_MUST_EXIST | DialogCode.FILE_EXPLORER;
      string? answer = ask_path(question, FLAGS | (can_be_several ? DialogCode.FILE_SEVERAL : 0), false);

      // Several files come as their folder and then each one's name.
      string[] parts = answer?.Split('\0') ?? [];
      return parts.Length > 1 ? parts[1..].Select(name => Path.Combine(parts[0], name)).ToList() : parts;
   }

   /// <summary>Asks where to save a file; null when cancelled.</summary>
   public static string? ask_new_file(FileQuestion question)
   {
      return ask_path(question, DialogCode.FILE_ASK_OVERWRITE | DialogCode.FILE_EXPLORER, true);
   }

   /// <summary>Asks for a folder; null when cancelled.</summary>
   public static string? ask_folder(string title)
   {
      using KeyboardPlace keyboard = KeyboardPlace.keep();
      const int LONGEST_FOLDER = 1024;
      char* path = stackalloc char[LONGEST_FOLDER];

      fixed (char* heading = title)
      {
         FolderDialog dialog = new()
         {
            owner = top_window,
            name = path,
            title = heading,
            flags = DialogCode.FOLDER_FILE_SYSTEM | DialogCode.FOLDER_RESIZABLE,
         };
         nint folder = Win32.SHBrowseForFolderW(ref dialog);

         if (folder == 0)
         {
            return null;
         }

         bool is_real = Win32.SHGetPathFromIDListW(folder, path) != 0;
         Win32.CoTaskMemFree(folder);
         return is_real ? new string(path) : null;
      }
   }

   /// <summary>The system's number of a color: blue, green, red from the highest byte.</summary>
   public static uint to_system(Rgba color) => PixelSurface.pack(new Rgba(color.b, color.g, color.r));

   /// <summary>The color with a number of the system.</summary>
   public static Rgba from_system(uint color)
   {
      byte[] channels = BitConverter.GetBytes(color);
      return new Rgba(channels[0], channels[1], channels[2]);
   }

   /// <summary>Shows the system's file dialog.</summary>
   /// <returns>What it wrote, without the zeros at its end, or null.</returns>
   private static string? ask_path(FileQuestion question, uint flags, bool is_new)
   {
      using KeyboardPlace keyboard = KeyboardPlace.keep();
      string patterns = string.Join(';', question.extensions.Select(extension => $"*{extension}"));
      string offered = (patterns.Length > 0 ? $"{patterns}\0{patterns}\0" : "") + "All files\0*.*\0\0";
      string extension = question.extensions.Count > 0 ? question.extensions[0].TrimStart('.') : "";
      char[] path = new char[LONGEST_PATH];
      question.name?.CopyTo(path);

      fixed (char* file = path, filter = offered, heading = question.title, folder = question.folder,
             ending = extension)
      {
         FileDialog dialog = new()
         {
            size = (uint)sizeof(FileDialog),
            owner = top_window,
            filter = filter,
            file = file,
            file_size = LONGEST_PATH,
            title = heading,
            initial_folder = folder,
            default_extension = extension.Length > 0 ? ending : null,
            flags = flags | DialogCode.FILE_HIDE_READ_ONLY | DialogCode.FILE_KEEP_FOLDER,
         };
         int is_chosen = is_new ? Win32.GetSaveFileNameW(ref dialog) : Win32.GetOpenFileNameW(ref dialog);
         return is_chosen == 0 ? null : new string(path, 0, new string(path).IndexOf("\0\0", StringComparison.Ordinal));
      }
   }
}
