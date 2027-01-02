using Jade.App.Controls;
using Jade.Core.Editing;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using XamlButton = Microsoft.UI.Xaml.Controls.Button;

namespace Jade.App.Native;

/// <summary>The system's icons for what the Studio has. Each is in the icon fonts of Windows 10 and 11.</summary>
internal static class Icons
{
   /// <summary>A page that no other icon is for.</summary>
   private const string OTHER_PAGE = "\uE7C3";

   public const string CLOSE = "\uE8BB";
   public const string HELP = "\uE897";
   public const string START = "\uE80F";
   public const string BUILD = "\uE7B8";
   public const string RUN = "\uE768";
   public const string STOP = "\uE71A";

   /// <summary>A tool that another part of the world adds to the map editor.</summary>
   public const string ADDED_TOOL = "\uE81E";

   private const double SIZE = 16;
   private const double SMALL_SIZE = 12;

   private static readonly Dictionary<ActionRole, string> roles = new()
   {
      [ActionRole.Add] = "\uE710", [ActionRole.Duplicate] = "\uE8C8", [ActionRole.Rename] = "\uE8AC",
      [ActionRole.Remove] = "\uE74D", [ActionRole.Up] = "\uE74A", [ActionRole.Down] = "\uE74B",
      [ActionRole.Clear] = "\uE894", [ActionRole.Browse] = "\uE838", [ActionRole.Play] = RUN,
      [ActionRole.Stop] = STOP, [ActionRole.First] = "\uE892", [ActionRole.Previous] = "\uE76B",
      [ActionRole.Next] = "\uE76C", [ActionRole.Save] = "\uE74E", [ActionRole.Undo] = "\uE7A7",
      [ActionRole.Redo] = "\uE7A6",
   };

   private static readonly Dictionary<string, string> pages = new()
   {
      ["world"] = "\uE909", ["assets"] = "\uE8B9", ["scripts"] = "\uE943", ["battle"] = "\uEA18",
      ["project"] = "\uE8B7", ["audio"] = "\uEC4F",
   };

   private static readonly Dictionary<MapTool, string> tools = new()
   {
      [MapTool.Paint] = "\uED63", [MapTool.Rectangle] = "\uE739", [MapTool.Fill] = "\uE790",
      [MapTool.Clear] = "\uE894", [MapTool.Erase] = "\uE75C", [MapTool.Pick] = "\uEF3C",
   };

   /// <summary>The icon of an action, or null.</summary>
   public static string? of(ActionRole role) => roles.GetValueOrDefault(role);

   /// <summary>The icon for a button whose text is only a sign, such as "&lt;" or "...", or null.</summary>
   public static string? of_sign(string label) => label.Any(char.IsLetterOrDigit) ? null : of(ActionRoles.of(label));

   /// <summary>The icon of a page.</summary>
   public static string of_page(string id) => pages.GetValueOrDefault(id, OTHER_PAGE);

   /// <summary>The icon of a tool of the map editor.</summary>
   public static string of(MapTool tool) => tools[tool];

   /// <summary>An icon.</summary>
   public static FontIcon icon(string glyph, bool is_small = false)
   {
      return new FontIcon
      {
         Glyph = glyph, FontSize = is_small ? SMALL_SIZE : SIZE,
         FontFamily = (FontFamily)Application.Current.Resources["SymbolThemeFontFamily"],
      };
   }

   /// <summary>A button that shows only an icon, without a border, as in Windows' command bars.</summary>
   /// <param name="glyph">The icon.</param>
   /// <param name="name">What it does, for its tooltip and for screen readers.</param>
   /// <param name="click">What a click does.</param>
   public static XamlButton button(string glyph, string name, Action click)
   {
      XamlButton made = new() { Content = icon(glyph) };
      make_plain(made);
      describe(made, name);
      made.Click += (_, _) => click();
      return made;
   }

   /// <summary>Gives a control without text a tooltip and a name for screen readers.</summary>
   public static void describe(FrameworkElement control, string name)
   {
      ToolTipService.SetToolTip(control, name);
      AutomationProperties.SetName(control, name);
   }

   /// <summary>Takes the border and the background of a button that the pointer isn't over.</summary>
   public static void make_plain(Control button)
   {
      const double PADDING = 8;
      button.Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
      button.BorderBrush = button.Background;
      button.BorderThickness = new Thickness(0);
      button.Padding = new Thickness(PADDING);
   }

   /// <summary>Takes the border and the background of a button that stays pressed while it isn't.</summary>
   public static void make_plain_until_chosen(ToggleButton button)
   {
      SolidColorBrush none = new(Microsoft.UI.Colors.Transparent);
      button.Resources["ToggleButtonBackground"] = none;
      button.Resources["ToggleButtonBorderBrush"] = none;
   }

   /// <summary>An icon with a text after it.</summary>
   public static StackPanel labelled(string glyph, string text)
   {
      return Build.row(icon(glyph), new TextBlock { Text = text, VerticalAlignment = VerticalAlignment.Center });
   }
}
