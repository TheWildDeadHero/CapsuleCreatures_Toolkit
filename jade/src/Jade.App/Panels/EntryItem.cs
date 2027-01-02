using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Markup;

namespace Jade.App.Panels;

/// <summary>
/// An entry in a tree. The tree asks for its row each time the entry scrolls into view, because a tree node that holds
/// a control shows only the name of the control's class.
/// </summary>
internal sealed partial class EntryItem(ListEntry entry, Action<string, bool> tick)
{
   private EntryRow? row;

   /// <summary>The entry shown.</summary>
   public ListEntry entry { get; private set; } = entry;

   /// <summary>Shows a newer entry with the same id.</summary>
   public void show(ListEntry newer)
   {
      entry = newer;
      row?.show(newer);
   }

   /// <summary>A new row for the entry; a row can't be in two places, and the tree may still keep an old one.</summary>
   public EntryRow make_row() => row = new EntryRow(entry, tick);

   /// <summary>The entry's text, which screen readers and the tree's search by typing use.</summary>
   public override string ToString() => entry.text;
}

/// <summary>Makes the rows of a tree's entries.</summary>
internal sealed partial class EntryRows : IValueConverter
{
   private const string NAME = "JadeEntryRows";

   private const string TEMPLATE =
      $$$"""
      <DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
         <ContentControl IsTabStop="False" Content="{Binding Content, Converter={StaticResource {{{NAME}}}}}"/>
      </DataTemplate>
      """;

   /// <summary>The template of a tree whose nodes hold an EntryItem.</summary>
   public static DataTemplate template()
   {
      // The template finds the converter among the application's resources.
      Application.Current.Resources.TryAdd(NAME, new EntryRows());
      return (DataTemplate)XamlReader.Load(TEMPLATE);
   }

   /// <inheritdoc/>
   public object? Convert(object value, Type targetType, object parameter, string language)
   {
      return (value as EntryItem)?.make_row();
   }

   /// <inheritdoc/>
   public object ConvertBack(object value, Type targetType, object parameter, string language)
   {
      throw new NotSupportedException();
   }
}
