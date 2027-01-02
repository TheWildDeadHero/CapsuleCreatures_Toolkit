using Jade.App.Controls;
using Jade.App.Views;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.UI;

namespace Jade.App.Maps;

/// <summary>
/// The pane beside the map: its layers, the current layer's settings or the attribute being painted, the border, the
/// tilesets and the palette.
/// </summary>
internal sealed partial class MapSidePane : UserControl
{
   private const double LAYER_LIST_HEIGHT = 170;

   private static readonly AttributeField[] fields = Enum.GetValues<AttributeField>();

   private static readonly string[] field_labels =
      ["Collision", "Elevation", "Behavior", "Encounter", "Encounter slot", "Environment tag"];

   private readonly ListView layers =
      new() { SelectionMode = ListViewSelectionMode.Single, Height = LAYER_LIST_HEIGHT };

   private readonly ComboBox layer_bg = combo("Background", Enumerable.Range(0, MapFormat.MAX_LAYERS)
                                                                      .Select(bg => $"BG{bg}").ToList());
   private readonly NumberBox layer_priority = number("Priority (0: front)", 0, MapFormat.MAX_PRIORITY);
   private readonly ComboBox layer_purpose = combo("Purpose", MapFormat.PURPOSES);
   private readonly StackPanel layer_settings;

   private readonly ComboBox field = combo("Attribute", field_labels);
   private readonly NumberBox field_value = number("Value", 0, 1);
   private readonly ComboBox field_behavior = combo("Behavior", []);
   private readonly ComboBox field_encounter = combo("Encounter", new[] { "Encounters", "No encounters" });
   private readonly StackPanel field_settings;

   private readonly BorderView border = new();
   private readonly NumberBox border_w = number("Width", 1, MapFormat.MAX_BORDER_SIZE);
   private readonly NumberBox border_h = number("Height", 1, MapFormat.MAX_BORDER_SIZE);
   private readonly TextBlock tilesets = Build.text();
   private readonly CheckBox every_metatile = new() { Content = "Dictionary: every metatile of the tilesets" };
   private readonly TextBlock palette_name = Build.text();
   private readonly PaletteView palette = new();
   private readonly Dialogs dialogs;

   private MapSession? session;

   /// <summary>True while the controls are being filled: their events are not the user's.</summary>
   private bool filling;

   /// <summary>Creates the pane.</summary>
   public MapSidePane()
   {
      // The pane's parts may stand apart, so a control in them is asked for the window.
      dialogs = new Dialogs(layers);
      layer_settings = Build.column(layer_bg, layer_priority, layer_purpose);
      field_settings = Build.column(field, field_value, field_behavior, field_encounter);
      ToolTipService.SetToolTip(
         border, "Fills the space outside the map. The current tile layer is painted, with the same tools as the " +
                 "map; it has no attributes and is always blocked.");
      ToolTipService.SetToolTip(
         every_metatile, "On: the map's cells index all metatiles of its tilesets in order, as imported maps do. " +
                         "Off: the dictionary lists the metatiles painted. The map looks the same either way.");

      // A pane of its own has its title already.
      TextBlock title = Build.heading("Layers (front to back)");
      title.Visibility = View.is_native ? Visibility.Collapsed : Visibility.Visible;
      StackPanel settings = Build.column(
         title,
         layers,
         Build.row(Build.button("Add layer...", "Add a tile layer on a free background", () => _ = add_layer()),
                   Build.button("Remove layer", "Remove the current tile layer and everything painted on it",
                                () => _ = remove_layer())),
         layer_settings,
         field_settings,
         new Expander
         {
            Header = "Border and map",
            HorizontalAlignment = HorizontalAlignment.Stretch,
            Content = Build.column(
               border,
               Build.row(border_w, border_h),
               Build.button("Backdrop color...", "The color behind every layer", () => _ = choose_backdrop()),
               Build.button("Remove empty chunks", "Remove the chunks without a painted cell",
                            () => session?.trim()),
               every_metatile),
         });

      settings_part = new ScrollViewer { Content = settings };
      palette_part = Build.rows(
         (Build.column(Build.button("Tilesets...", "Choose the tilesets this map draws from",
                                    () => _ = choose_tilesets()), tilesets), GridLength.Auto),
         (palette, Build.share()),
         (palette_name, GridLength.Auto));

      if (!View.is_native)
      {
         Content = Build.rows((settings_part, Build.share()), (palette_part, Build.share()));
      }

      listen();
   }

   /// <summary>The layers, the attribute being painted and the border.</summary>
   public FrameworkElement settings_part { get; }

   /// <summary>The tilesets and their metatiles.</summary>
   public FrameworkElement palette_part { get; }

   /// <summary>Shows a session, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      filling = true;
      fill_layers();
      fill_settings();
      filling = false;
      border.show(session);
      palette.show(session);
   }

   /// <summary>Shows what is painted next.</summary>
   public void show_pick()
   {
      filling = true;
      fill_field();
      filling = false;
      palette.refresh_pick();
      show_name(null);
   }

   private static ComboBox combo(string header, IReadOnlyList<string> choices)
   {
      return new ComboBox
      {
         Header = header, ItemsSource = choices, HorizontalAlignment = HorizontalAlignment.Stretch,
      };
   }

   private static NumberBox number(string header, double lowest, double highest)
   {
      return new NumberBox
      {
         Header = header, Minimum = lowest, Maximum = highest, Value = lowest,
         SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Compact,
      };
   }

   private void listen()
   {
      layers.SelectionChanged += (_, _) => user_changed(() =>
      {
         if (layers.SelectedItem is LayerRow row)
         {
            session!.select_layer(row.layer);
         }
      });
      layer_bg.SelectionChanged += (_, _) => user_changed(edit_layer);
      layer_purpose.SelectionChanged += (_, _) => user_changed(edit_layer);
      number_changed(layer_priority, _ => edit_layer());

      field.SelectionChanged += (_, _) => user_changed(() => session!.select_field(fields[field.SelectedIndex]));
      field_behavior.SelectionChanged += (_, _) => user_changed(
         () => session!.select_behavior(field_behavior.SelectedItem as string));
      field_encounter.SelectionChanged += (_, _) => user_changed(
         () => session!.select_value(field_encounter.SelectedIndex == 0 ? 1 : 0));
      number_changed(field_value, value => session!.select_value(value));

      number_changed(border_w, value => session!.resize_border(value, (int)border_h.Value));
      number_changed(border_h, value => session!.resize_border((int)border_w.Value, value));
      every_metatile.Click += (_, _) => user_changed(() => session!.set_uses_all(every_metatile.IsChecked == true));
      palette.hovered += show_name;
   }

   private void user_changed(Action change)
   {
      if (!filling && session is not null)
      {
         change();
      }
   }

   private void number_changed(NumberBox box, Action<int> change)
   {
      box.ValueChanged += (_, e) => user_changed(() =>
      {
         // An emptied box is not a number: it shows the old value again.
         if (double.IsNaN(e.NewValue))
         {
            box.Value = e.OldValue;
         }
         else
         {
            change((int)e.NewValue);
         }
      });
   }

   // -- filling ---------------------------------------------------------------------------------------------------

   private void fill_layers()
   {
      List<(int? layer, string label, bool shown)> wanted = [];

      if (session?.map is JsonObject map)
      {
         wanted.Add((null, "Attributes (collision, behavior, ...)", session.attributes_shown));
         wanted.AddRange(Enumerable.Reverse(MapLayers.draw_order(map)).Select(
            index => ((int?)index, MapLayers.label(session.layers[index]), session.is_shown(index))));
      }

      // Rows are reused: this also runs from the list's own events, where replacing them is not safe.
      while (layers.Items.Count > wanted.Count)
      {
         layers.Items.RemoveAt(layers.Items.Count - 1);
      }

      while (layers.Items.Count < wanted.Count)
      {
         layers.Items.Add(new LayerRow(show_layer));
      }

      for (int i = 0; i < wanted.Count; i++)
      {
         LayerRow row = (LayerRow)layers.Items[i];
         row.show(wanted[i].layer, wanted[i].label, wanted[i].shown);

         if (wanted[i].layer == session!.layer)
         {
            layers.SelectedItem = row;
         }
      }
   }

   private void show_layer(int? layer, bool shown)
   {
      if (layer is int index)
      {
         session?.show_layer(index, shown);
      }
      else
      {
         session?.show_attributes(shown);
      }
   }

   private void fill_settings()
   {
      layer_settings.Visibility = session?.layer is null ? Visibility.Collapsed : Visibility.Visible;
      field_settings.Visibility = session?.layer is null ? Visibility.Visible : Visibility.Collapsed;

      if (session?.map is not JsonObject map)
      {
         tilesets.Text = "";
         return;
      }

      if (session.layer is int index)
      {
         JsonObject layer = session.layers[index];
         layer_bg.SelectedIndex = MapLayers.bg(layer);
         layer_priority.Value = MapLayers.priority(layer);
         layer_purpose.SelectedItem = MapLayers.purpose(layer);
      }

      IReadOnlyList<string> behaviors = session.world.behavior_names;

      if (field_behavior.ItemsSource is not IReadOnlyList<string> listed || !listed.SequenceEqual(behaviors))
      {
         field_behavior.ItemsSource = behaviors;
      }

      fill_field();
      MapBorder pattern = MapBorder.of(map);
      (border_w.Value, border_h.Value) = (pattern.w, pattern.h);
      every_metatile.IsChecked = MapDictionary.uses_all(map);
      List<string> uses = session.palette.Select(section => section.tileset).ToList();
      tilesets.Text = uses.Count > 0 ? string.Join(", ", uses) : "none yet";
   }

   private void fill_field()
   {
      if (session is null)
      {
         return;
      }

      static Visibility when(bool shown) => shown ? Visibility.Visible : Visibility.Collapsed;
      AttributeField chosen = session.field;
      field.SelectedIndex = Array.IndexOf(fields, chosen);
      field_value.Maximum = AttributeCell.highest(chosen);
      field_value.Value = session.field_value;
      field_behavior.SelectedItem = session.field_behavior;
      field_encounter.SelectedIndex = session.field_value != 0 ? 0 : 1;
      field_behavior.Visibility = when(chosen == AttributeField.Behavior);
      field_encounter.Visibility = when(chosen == AttributeField.Encounter);
      field_value.Visibility = when(chosen is not (AttributeField.Behavior or AttributeField.Encounter));
   }

   /// <summary>Names the metatile under the mouse, or what is picked.</summary>
   private void show_name(string? hovered)
   {
      palette_name.Text = hovered ?? session?.stamp switch
      {
         null => "",
         { is_single: true } one => one[0, 0] ?? "",
         Stamp several => $"{several.w} x {several.h} metatiles",
      };
   }

   // -- actions ---------------------------------------------------------------------------------------------------

   private void edit_layer()
   {
      session!.set_layer(layer_bg.SelectedIndex, (int)layer_priority.Value,
                         layer_purpose.SelectedItem as string ?? MapFormat.DEFAULT_PURPOSE);
   }

   private async Task add_layer()
   {
      if (session?.map is not JsonObject map)
      {
         return;
      }

      List<int> free = Enumerable.Reverse(MapLayers.free_bgs(map)).ToList();

      if (free.Count == 0)
      {
         await dialogs.tell("Add layer", "The map already uses all four backgrounds.");
         return;
      }

      List<string> labels = free.Select(bg => bg == 0 ? "BG0 (shared with text windows)" : $"BG{bg}").ToList();

      if (await dialogs.ask_choice("Add layer", "Background for the new layer", labels) is int choice)
      {
         session.add_layer(free[choice]);
      }
   }

   private async Task remove_layer()
   {
      if (session is { map: JsonObject map, layer: int index } && MapLayers.is_used(map, index) &&
          !await dialogs.confirm("Remove layer", $"Remove {MapLayers.label(session.layers[index])} and the metatiles " +
                                                 "painted on it? Undo brings it back.", "Remove"))
      {
         return;
      }

      session?.remove_layer();
   }

   private async Task choose_tilesets()
   {
      if (session?.map is not JsonObject map)
      {
         return;
      }

      IReadOnlyList<string> offered = session.world.tileset_names;

      if (offered.Count == 0)
      {
         await dialogs.tell("Tilesets", "This world has no tilesets yet.");
      }
      else if (await dialogs.ask_names("Tilesets", $"Tilesets {session.map_name} draws from:", offered,
                                       session.world.tilesets_of(map)) is List<string> chosen)
      {
         session.set_tilesets(chosen);
      }
   }

   private async Task choose_backdrop()
   {
      if (session?.map is JsonObject map &&
          await dialogs.ask_color("Backdrop color", ViewColors.parse(map.text("backdrop"))) is Color color)
      {
         session.set_backdrop($"#{color.R:x2}{color.G:x2}{color.B:x2}");
      }
   }

   /// <summary>A layer in the list: whether it is shown, and its name.</summary>
   private sealed partial class LayerRow : StackPanel
   {
      private readonly CheckBox box = new() { MinWidth = 0 };
      private readonly TextBlock label = new() { VerticalAlignment = VerticalAlignment.Center };

      public LayerRow(Action<int?, bool> show_layer)
      {
         Orientation = Orientation.Horizontal;
         Spacing = Build.SPACING;
         Children.Add(box);
         Children.Add(label);
         ToolTipService.SetToolTip(box, "Show or hide");
         box.Click += (_, _) => show_layer(layer, box.IsChecked == true);
      }

      /// <summary>The tile layer's index, or null for the attributes.</summary>
      public int? layer { get; private set; }

      public void show(int? shown_layer, string text, bool is_shown)
      {
         layer = shown_layer;
         label.Text = text;
         box.IsChecked = is_shown;
      }
   }
}
