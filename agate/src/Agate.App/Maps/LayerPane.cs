using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>The map's layers, and the current layer's settings or the attribute being painted.</summary>
internal sealed class LayerPane : Window
{
   private const int LABEL_WIDTH = 96;

   private static readonly AttributeField[] fields = Enum.GetValues<AttributeField>();

   private static readonly string[] field_labels =
      ["Collision", "Elevation", "Behavior", "Encounter", "Encounter slot", "Environment tag"];

   private readonly CheckList layers;
   private readonly Button add;
   private readonly Button remove;

   private readonly Label bg_label;
   private readonly ComboBox bg;
   private readonly Label priority_label;
   private readonly NumberBox priority;
   private readonly Label purpose_label;
   private readonly ComboBox purpose;

   private readonly Label field_label;
   private readonly ComboBox field;
   private readonly Label value_label;
   private readonly NumberBox field_value;
   private readonly ComboBox field_behavior;
   private readonly ComboBox field_encounter;

   private MapSession? session;

   /// <summary>The layers in the list's order; null is the attributes.</summary>
   private List<int?> listed = [];

   /// <summary>Creates the pane.</summary>
   public LayerPane(Element parent, Tips tips) : base(parent)
   {
      layers = new CheckList(this);
      add = new Button(this, "Add layer...", add_layer);
      remove = new Button(this, "Remove layer", remove_layer);

      bg_label = new Label(this, "Background");
      bg = new ComboBox(this, Enumerable.Range(0, MapFormat.MAX_LAYERS).Select(i => $"BG{i}").ToList());
      priority_label = new Label(this, "Priority (0: front)");
      priority = new NumberBox(this, 0, MapFormat.MAX_PRIORITY);
      purpose_label = new Label(this, "Purpose");
      purpose = new ComboBox(this, MapFormat.PURPOSES);

      field_label = new Label(this, "Attribute");
      field = new ComboBox(this, field_labels);
      value_label = new Label(this, "Value");
      field_value = new NumberBox(this, 0, 1);
      field_behavior = new ComboBox(this, []);
      field_encounter = new ComboBox(this, ["Encounters", "No encounters"]);

      tips.add(layers, "Front to back. A tick shows the layer; the chosen one is painted.");
      tips.add(add, "Add a tile layer on a free background");
      tips.add(remove, "Remove the current tile layer and everything painted on it");
      listen();
      show_settings();
   }

   /// <summary>Shows a session, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      List<(string label, bool ticked)> rows = [];
      listed = [];

      if (session?.map is JsonObject map)
      {
         listed.Add(null);
         rows.Add(("Attributes (collision, behavior, ...)", session.attributes_shown));

         foreach (int index in Enumerable.Reverse(MapLayers.draw_order(map)))
         {
            listed.Add(index);
            rows.Add((MapLayers.label(session.layers[index]), session.is_shown(index)));
         }
      }

      layers.show(rows, session is null ? -1 : listed.IndexOf(session.layer));
      show_settings();
      show_field();
   }

   /// <summary>Shows the attribute painted next.</summary>
   public void show_field()
   {
      if (session is null)
      {
         return;
      }

      AttributeField chosen = session.field;
      bool is_on = session.layer is null;
      field.selected = Array.IndexOf(fields, chosen);
      field_value.maximum = (int)AttributeCell.highest(chosen);
      field_value.number = (int)session.field_value;
      field_behavior.choices = session.world.behavior_names;
      field_behavior.selected_text = session.field_behavior;
      field_encounter.selected = session.field_value != 0 ? 0 : 1;
      field_behavior.show(is_on && chosen == AttributeField.Behavior);
      field_encounter.show(is_on && chosen == AttributeField.Encounter);
      field_value.show(is_on && chosen is not (AttributeField.Behavior or AttributeField.Encounter));
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      const int SETTINGS = 3;
      PixelRect space = new PixelRect(0, 0, w, h).grown(-Metrics.SPACING);

      // The settings of a layer and of an attribute take the same place; only one of them is shown.
      PixelRect settings = Metrics.take_bottom(ref space, SETTINGS * (Metrics.ROW + Metrics.SPACING));
      PixelRect buttons = Metrics.take_bottom(ref space);
      add.place(Metrics.take_left(ref buttons, (buttons.w - Metrics.SPACING) / 2));
      remove.place(buttons);
      layers.place(space);

      PixelRect first = Metrics.take_top(ref settings);
      PixelRect second = Metrics.take_top(ref settings);
      PixelRect third = Metrics.take_top(ref settings);
      PixelRect first_again = first;
      PixelRect second_again = second;
      bg.place(Metrics.take_label(ref first, bg_label, LABEL_WIDTH));
      priority.place(Metrics.take_label(ref second, priority_label, LABEL_WIDTH));
      purpose.place(Metrics.take_label(ref third, purpose_label, LABEL_WIDTH));

      field.place(Metrics.take_label(ref first_again, field_label, LABEL_WIDTH));
      PixelRect value_box = Metrics.take_label(ref second_again, value_label, LABEL_WIDTH);
      field_value.place(value_box);
      field_behavior.place(value_box);
      field_encounter.place(value_box);
   }

   private void listen()
   {
      layers.chosen += row => session?.select_layer(listed[row]);
      layers.ticked += show_layer;
      bg.changed += edit_layer;
      purpose.changed += edit_layer;
      priority.changed += _ => edit_layer();
      field.changed += () => session?.select_field(fields[field.selected]);
      field_value.changed += _ => session?.select_value(field_value.number);
      field_behavior.changed += () => session?.select_behavior(field_behavior.selected_text);
      field_encounter.changed += () => session?.select_value(field_encounter.selected == 0 ? 1 : 0);
   }

   private void show_layer(int row, bool shown)
   {
      if (listed[row] is int index)
      {
         session?.show_layer(index, shown);
      }
      else
      {
         session?.show_attributes(shown);
      }
   }

   private void show_settings()
   {
      bool is_tiles = session?.layer is not null;
      bool is_attributes = session?.map is not null && !is_tiles;

      if (session?.layer is int index)
      {
         JsonObject layer = session.layers[index];
         bg.selected = MapLayers.bg(layer);
         priority.number = MapLayers.priority(layer);
         purpose.selected_text = MapLayers.purpose(layer);
      }

      foreach (Element element in new Element[] { bg_label, bg, priority_label, purpose_label, purpose })
      {
         element.show(is_tiles);
      }

      priority.show(is_tiles);
      field_label.show(is_attributes);
      field.show(is_attributes);
      value_label.show(is_attributes);

      if (!is_attributes)
      {
         field_value.show(false);
         field_behavior.show(false);
         field_encounter.show(false);
      }
   }

   private void edit_layer()
   {
      session?.set_layer(bg.selected, priority.number, purpose.selected_text ?? MapFormat.DEFAULT_PURPOSE);
   }

   private void add_layer()
   {
      if (session?.map is not JsonObject map)
      {
         return;
      }

      List<int> free = Enumerable.Reverse(MapLayers.free_bgs(map)).ToList();

      if (free.Count == 0)
      {
         Dialogs.tell("Add layer", "The map already uses all four backgrounds.");
         return;
      }

      List<string> labels = free.Select(b => b == 0 ? "BG0 (shared with text windows)" : $"BG{b}").ToList();

      if (Dialogs.ask_choice("Add layer", "Background for the new layer", labels) is int choice)
      {
         session.add_layer(free[choice]);
      }
   }

   private void remove_layer()
   {
      if (session is { map: JsonObject map, layer: int index } && MapLayers.is_used(map, index) &&
          !Dialogs.confirm("Remove layer", $"Remove {MapLayers.label(session.layers[index])} and the metatiles " +
                                           "painted on it? Undo brings it back."))
      {
         return;
      }

      session?.remove_layer();
   }
}
