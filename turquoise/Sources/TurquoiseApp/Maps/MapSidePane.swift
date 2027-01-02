import SwiftUI
import TurquoiseCore

/// The pane beside the map: its layers, the current layer's settings or the attribute being painted, the border, the
/// tilesets and the palette.
struct MapSidePane: View
{
   private static let SMALLEST_SETTINGS: CGFloat = 180
   private static let SMALLEST_PALETTE: CGFloat = 120

   @ObservedObject var model: StudioModel

   var body: some View
   {
      if let session = model.session, let map = session.map
      {
         // Not the system's split view: in a window whose content goes up behind the toolbar, what scrolls in it
         // starts behind the toolbar too.
         PaneSplit(is_horizontal: false, panes: [
            SplitPane("settings", least: MapSidePane.SMALLEST_SETTINGS, stretches: true, settings(session, map)),
            SplitPane("palette", least: MapSidePane.SMALLEST_PALETTE, stretches: true, palette(session, map)),
         ])
      }
      else
      {
         Color.clear
      }
   }

   private func settings(_ session: MapSession, _ map: JsonObject) -> some View
   {
      ScrollView
      {
         VStack(alignment: .leading, spacing: Spacing.LARGE)
         {
            LayerSection(session: session, map: map)
            Divider()

            if let layer = session.layer
            {
               LayerSettings(session: session, layer: session.layers[layer])
            }
            else
            {
               AttributeSettings(session: session)
            }

            Divider()
            BorderSection(model: model, session: session, map: map)
         }
         .padding(Spacing.SMALL)
         .frame(maxWidth: .infinity, alignment: .leading)
      }
   }

   private func palette(_ session: MapSession, _ map: JsonObject) -> some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         let uses = session.palette.map(\.tileset)
         Button("Tilesets...") { MapSidePane.choose_tilesets(session, map) }
            .help("Choose the tilesets this map draws from")
         Text(uses.isEmpty ? "none yet" : uses.joined(separator: ", ")).foregroundColor(.secondary)
         PaletteHost(model: model)
         Text(picked_name(session)).lineLimit(1)
      }
      .padding(Spacing.SMALL)
   }

   /// The metatile under the mouse, or what is picked.
   private func picked_name(_ session: MapSession) -> String
   {
      if let hovered = model.hovered_metatile
      {
         return hovered
      }

      guard let stamp = session.stamp else
      {
         return " "
      }

      return stamp.is_single ? stamp[0, 0] ?? " " : "\(stamp.w) x \(stamp.h) metatiles"
   }

   private static func choose_tilesets(_ session: MapSession, _ map: JsonObject)
   {
      let offered = session.world.tileset_names

      if offered.isEmpty
      {
         Dialogs.tell("Tilesets", "This world has no tilesets yet.")
      }
      else if let chosen = Dialogs.ask_names("Tilesets", "Tilesets \(session.map_name ?? "") draws from:", offered,
                                             ticked: session.world.tilesets(of: map))
      {
         session.set_tilesets(chosen)
      }
   }
}

/// The map's layers, front to back.
private struct LayerSection: View
{
   let session: MapSession
   let map: JsonObject

   var body: some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         Text("Layers (front to back)").font(.headline)

         row(nil, "Attributes (collision, behavior, ...)", session.attributes_shown) { session.show_attributes($0) }

         ForEach(MapLayers.draw_order(map).reversed(), id: \.self) { index in
            row(index, MapLayers.label(session.layers[index]), session.is_shown(index))
            {
               session.show_layer(index, $0)
            }
         }

         HStack
         {
            Button("Add layer...", action: add).help("Add a tile layer on a free background")
            Button("Remove layer", action: remove)
               .help("Remove the current tile layer and everything painted on it")
         }
      }
   }

   private func row(_ index: Int?, _ label: String, _ shown: Bool, show: @escaping (Bool) -> Void) -> some View
   {
      let is_current = session.layer == index

      return HStack
      {
         Toggle("Shown", isOn: Binding { shown } set: { show($0) }).labelsHidden().help("Show or hide")

         Button { session.select_layer(index) }
         label:
         {
            Text(label).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
         }
         .buttonStyle(.plain)
         .accessibilityAddTraits(is_current ? .isSelected : [])
      }
      .padding(.horizontal, Spacing.SMALL)
      .background(is_current ? Color(nsColor: .selectedContentBackgroundColor) : .clear)
      .foregroundColor(is_current ? Color(nsColor: .alternateSelectedControlTextColor) : .primary)
   }

   private func add()
   {
      let free = Array(MapLayers.free_bgs(map).reversed())

      guard !free.isEmpty else
      {
         Dialogs.tell("Add layer", "The map already uses all four backgrounds.")
         return
      }

      let labels = free.map { $0 == 0 ? "BG0 (shared with text windows)" : "BG\($0)" }

      if let choice = Dialogs.ask_choice("Add layer", "Background for the new layer", labels)
      {
         session.add_layer(bg: free[choice])
      }
   }

   private func remove()
   {
      if let layer = session.layer, MapLayers.is_used(map, layer: layer),
         !Dialogs.confirm("Remove layer", "Remove \(MapLayers.label(session.layers[layer])) and the metatiles " +
                                          "painted on it? Undo brings it back.", action: "Remove")
      {
         return
      }

      session.remove_layer()
   }
}

/// The current tile layer's background, priority and purpose.
private struct LayerSettings: View
{
   let session: MapSession
   let layer: JsonObject

   private var bg: Int { MapLayers.bg(layer) }
   private var priority: Int { MapLayers.priority(layer) }
   private var purpose: String { MapLayers.purpose(layer) }

   var body: some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         Picker("Background", selection: Binding { bg }
                                         set: { session.set_layer(bg: $0, priority: priority, purpose: purpose) })
         {
            ForEach(0..<MapFormat.MAX_LAYERS, id: \.self) { Text("BG\($0)") }
         }

         NumberField(label: "Priority (0: front)", value: priority, range: 0...MapFormat.MAX_PRIORITY)
         {
            session.set_layer(bg: bg, priority: $0, purpose: purpose)
         }

         Picker("Purpose", selection: Binding { purpose }
                                      set: { session.set_layer(bg: bg, priority: priority, purpose: $0) })
         {
            ForEach(MapFormat.PURPOSES, id: \.self) { Text($0) }
         }
      }
   }
}

/// The attribute being painted and its value.
private struct AttributeSettings: View
{
   private static let LABELS: [(field: AttributeField, label: String)] =
   [
      (.collision, "Collision"), (.elevation, "Elevation"), (.behavior, "Behavior"), (.encounter, "Encounter"),
      (.slot, "Encounter slot"), (.env, "Environment tag"),
   ]

   let session: MapSession

   var body: some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         Picker("Attribute", selection: Binding { session.field } set: { session.select_field($0) })
         {
            ForEach(AttributeSettings.LABELS, id: \.field) { Text($0.label) }
         }

         switch session.field
         {
            case .behavior:
               Picker("Behavior", selection: Binding { session.field_behavior ?? "" }
                                             set: { session.select_behavior($0) })
               {
                  ForEach(session.world.behavior_names.distinct(), id: \.self) { Text($0) }
               }

            case .encounter:
               Picker("Encounter", selection: Binding { session.field_value } set: { session.select_value($0) })
               {
                  Text("Encounters").tag(1)
                  Text("No encounters").tag(0)
               }

            case .collision, .elevation, .slot, .env:
               NumberField(label: "Value", value: session.field_value, range: 0...session.field.highest)
               {
                  session.select_value($0)
               }
         }
      }
   }
}

/// The border pattern and the settings of the whole map.
private struct BorderSection: View
{
   @ObservedObject var model: StudioModel
   let session: MapSession
   let map: JsonObject

   var body: some View
   {
      let border = MapBorder(of: map)

      DisclosureGroup("Border and map")
      {
         VStack(alignment: .leading, spacing: Spacing.SMALL)
         {
            BorderHost(model: model)
               .help("Fills the space outside the map. The current tile layer is painted, with the same tools as the " +
                     "map; it has no attributes and is always blocked.")

            NumberField(label: "Width", value: border.w, range: 1...MapFormat.MAX_BORDER_SIZE)
            {
               session.resize_border(w: $0, h: border.h)
            }

            NumberField(label: "Height", value: border.h, range: 1...MapFormat.MAX_BORDER_SIZE)
            {
               session.resize_border(w: border.w, h: $0)
            }

            Button("Backdrop color...", action: choose_backdrop).help("The color behind every layer")
            Button("Remove empty chunks") { session.trim() }.help("Remove the chunks without a painted cell")

            Toggle("Dictionary: every metatile of the tilesets",
                   isOn: Binding { MapDictionary.uses_all(map) } set: { session.set_uses_all($0) })
               .help("On: the map's cells index all metatiles of its tilesets in order, as imported maps do. Off: " +
                     "the dictionary lists the metatiles painted. The map looks the same either way.")
         }
         .padding(.top, Spacing.SMALL)
         .frame(maxWidth: .infinity, alignment: .leading)
      }
   }

   private func choose_backdrop()
   {
      if let color = Dialogs.ask_color("Backdrop color", start: ViewColors.backdrop(of: map))
      {
         session.set_backdrop(color.manifest_text)
      }
   }
}
