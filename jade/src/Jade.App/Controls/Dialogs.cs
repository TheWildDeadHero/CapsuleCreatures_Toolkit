using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.UI;

namespace Jade.App.Controls;

/// <summary>The questions the editor asks.</summary>
internal sealed class Dialogs(UIElement owner)
{
   /// <summary>Most width of a dialog with pictures beside each other.</summary>
   private const double WIDE_DIALOG = 720.0;

   /// <summary>Windows shows one dialog at a time; asking while one is open counts as cancelled.</summary>
   private static bool is_open;

   /// <summary>Shows a message.</summary>
   public async Task tell(string title, string message)
   {
      await show(title, Build.text(message), null, null, "Close");
   }

   /// <summary>Asks whether to go ahead.</summary>
   public async Task<bool> confirm(string title, string question, string action)
   {
      return await show(title, Build.text(question), action, null, "Cancel") == ContentDialogResult.Primary;
   }

   /// <summary>Asks what to do with unsaved changes.</summary>
   /// <returns>True: save them, false: drop them, null: cancel.</returns>
   public async Task<bool?> ask_to_save(string question)
   {
      return await show("Unsaved changes", Build.text(question), "Save", "Don't save", "Cancel") switch
      {
         ContentDialogResult.Primary => true,
         ContentDialogResult.Secondary => false,
         _ => null,
      };
   }

   /// <summary>Shows something to choose from, and asks whether to take it.</summary>
   public async Task<bool> accept(string title, UIElement content, string action)
   {
      return await show(title, content, action, null, "Cancel", dialog =>
         dialog.Resources["ContentDialogMaxWidth"] = WIDE_DIALOG) == ContentDialogResult.Primary;
   }

   /// <summary>Asks for a name; null when cancelled or empty.</summary>
   public async Task<string?> ask_name(string title, string label, string start = "")
   {
      TextBox box = new() { Header = label, Text = start };
      ContentDialogResult answer = await show(title, box, "OK", null, "Cancel");
      string name = box.Text.Trim();
      return answer == ContentDialogResult.Primary && name.Length > 0 ? name : null;
   }

   /// <summary>Asks for one of some choices; null when cancelled.</summary>
   public async Task<int?> ask_choice(string title, string label, IReadOnlyList<string> choices, int start = 0)
   {
      ComboBox box = new() { Header = label, ItemsSource = choices, SelectedIndex = start };
      return await show(title, box, "OK", null, "Cancel") == ContentDialogResult.Primary ? box.SelectedIndex : null;
   }

   /// <summary>Asks for any number of some names; null when cancelled.</summary>
   public async Task<List<string>?> ask_names(string title, string label, IReadOnlyList<string> names,
                                              IReadOnlyCollection<string> ticked)
   {
      const double LIST_HEIGHT = 320;
      List<CheckBox> boxes = names.Select(n => new CheckBox { Content = n, IsChecked = ticked.Contains(n) }).ToList();
      ScrollViewer list = new() { Content = Build.column([.. boxes]), MaxHeight = LIST_HEIGHT };
      ContentDialogResult answer = await show(title, Build.column(Build.text(label), list), "OK", null, "Cancel");
      return answer == ContentDialogResult.Primary
         ? names.Where((_, i) => boxes[i].IsChecked == true).ToList()
         : null;
   }

   /// <summary>Asks for a color; null when cancelled.</summary>
   public async Task<Color?> ask_color(string title, Color start)
   {
      ColorPicker picker = new() { Color = start, IsAlphaEnabled = false };
      return await show(title, picker, "OK", null, "Cancel") == ContentDialogResult.Primary ? picker.Color : null;
   }

   /// <summary>Shows a form that can be accepted while a condition holds.</summary>
   public async Task<bool> show_form(string title, UIElement content, string action, Core.Panels.Panel form,
                                     Func<bool>? can_accept)
   {
      ScrollViewer place = new() { Content = content };
      return await show(title, place, action, null, "Cancel", dialog =>
      {
         void check() => dialog.IsPrimaryButtonEnabled = can_accept?.Invoke() != false;
         form.changed += check;
         check();
      }) == ContentDialogResult.Primary;
   }

   private async Task<ContentDialogResult> show(string title, UIElement content, string? primary, string? secondary,
                                                string close, Action<ContentDialog>? prepare = null)
   {
      if (is_open)
      {
         return ContentDialogResult.None;
      }

      ContentDialog dialog = new()
      {
         XamlRoot = owner.XamlRoot,
         Title = title,
         Content = content,
         PrimaryButtonText = primary ?? "",
         SecondaryButtonText = secondary ?? "",
         CloseButtonText = close,
         DefaultButton = primary is null ? ContentDialogButton.Close : ContentDialogButton.Primary,
      };
      prepare?.Invoke(dialog);
      is_open = true;

      try
      {
         return await dialog.ShowAsync();
      }
      finally
      {
         is_open = false;
      }
   }
}
