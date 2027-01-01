using Jade.App.Controls;
using Jade.App.Panels;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Jade.App.Native;

/// <summary>The search in the title bar, for pages and commands.</summary>
internal sealed class SearchField
{
   private const double WIDTH = 360;

   /// <summary>Creates it.</summary>
   /// <param name="studio">What it searches.</param>
   public SearchField(Studio studio)
   {
      KeyboardAccelerator keys = new() { Key = VirtualKey.E, Modifiers = VirtualKeyModifiers.Control };
      keys.Invoked += (_, e) =>
      {
         box.Focus(FocusState.Keyboard);
         e.Handled = true;
      };
      box.KeyboardAccelerators.Add(keys);
      box.TextChanged += (_, e) =>
      {
         if (e.Reason == AutoSuggestionBoxTextChangeReason.UserInput)
         {
            box.ItemsSource = studio.find(box.Text).Select(found => new FindingRow(found)).ToList();
         }
      };
      box.QuerySubmitted += (_, e) =>
      {
         Finding? chosen = (e.ChosenSuggestion as FindingRow)?.finding ?? studio.find(e.QueryText).FirstOrDefault();

         if (chosen is null)
         {
            return;
         }

         box.Text = "";
         box.ItemsSource = null;

         // The list closes first: a command may open a dialog.
         box.DispatcherQueue.TryEnqueue(() => chosen.run());
      };
   }

   /// <summary>The control.</summary>
   public AutoSuggestBox box { get; } = new()
   {
      PlaceholderText = "Search pages and commands (Ctrl+E)", QueryIcon = new SymbolIcon(Symbol.Find), Width = WIDTH,
      UpdateTextOnSelect = false, VerticalAlignment = VerticalAlignment.Center,
   };

   /// <summary>Something found, and where.</summary>
   private sealed partial class FindingRow : UserControl
   {
      public FindingRow(Finding finding)
      {
         this.finding = finding;
         string keys = finding.shortcut is null ? "" : $"  \u00b7  {finding.shortcut}";
         TextBlock place = new() { Text = $"{finding.place}{keys}", TextTrimming = TextTrimming.CharacterEllipsis };
         Looks.apply(place, TextStyle.Muted);
         StackPanel lines = Build.column(
            new TextBlock { Text = finding.title, TextTrimming = TextTrimming.CharacterEllipsis }, place);
         lines.Spacing = 0;
         Content = lines;
      }

      /// <summary>What was found.</summary>
      public Finding finding { get; }
   }
}
