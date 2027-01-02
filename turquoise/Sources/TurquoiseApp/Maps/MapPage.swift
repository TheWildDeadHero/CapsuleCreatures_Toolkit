import SwiftUI
import TurquoiseCore

/// The map editor: the maps on the left, the map and its tools in the middle, the layers and the palette on the right.
struct MapPage: View
{
   private static let LIST_WIDTH: CGFloat = 264
   private static let SIDE_WIDTH: CGFloat = 320
   private static let SMALLEST_LIST: CGFloat = 220
   private static let SMALLEST_SIDE: CGFloat = 280
   private static let SMALLEST_MAP: CGFloat = 360
   private static let ZOOM_WIDTH: CGFloat = 90

   private static let TOOLS: [(tool: MapTool, label: String, tip: String)] =
   [
      (.paint, "Paint", "Paint the chosen metatile, or attribute, along a drag"),
      (.rectangle, "Rectangle", "Drag a rectangle"),
      (.fill, "Fill", "Fill the area that shows the same thing on the current layer"),
      (.clear, "Clear", "Remove the current layer's metatile; the cell stays painted on the other layers"),
      (.erase, "Erase", "Unpaint cells on every layer: the border shows there and they are always blocked"),
      (.pick, "Pick", "Take what a cell shows (a right click does this with every tool)"),
   ]

   /// The system's symbols for the tools, by their names in the program, for the Mac layout's bar.
   private static let SYMBOLS: [MapTool: String] =
      [.paint: "paintbrush.pointed", .rectangle: "rectangle.dashed", .fill: "paintpalette", .clear: "square.slash",
       .erase: "eraser", .pick: "eyedropper"]
   private static let EXTRA_SYMBOLS = ["events": "flag", "objects": "person", "encounters": "pawprint"]
   private static let SYMBOL_WIDTH: CGFloat = 20

   private static let ATTRIBUTES = "attributes"
   private static let MARKS_WIDTH: CGFloat = 150

   /// Whether it is in the Mac layout, whose tools are symbols.
   let is_native: Bool

   /// Whether the layers and the palette are shown.
   let shows_side: Bool

   @EnvironmentObject private var model: StudioModel

   var body: some View
   {
      let maps = SplitPane("maps", wanted: MapPage.LIST_WIDTH, least: MapPage.SMALLEST_LIST, MapTree(model: model))
      let map = SplitPane("map", least: MapPage.SMALLEST_MAP, stretches: true, middle)
      let side = SplitPane("side", wanted: MapPage.SIDE_WIDTH, least: MapPage.SMALLEST_SIDE, MapSidePane(model: model))

      PaneSplit(is_horizontal: true, panes: [maps, map] + (shows_side ? [side] : []),
                memory: is_native ? PaneMemory(settings: model.studio.settings) : nil)
   }

   private var middle: some View
   {
      VStack(alignment: .leading, spacing: Spacing.SMALL)
      {
         tools

         if let extra = model.session?.extra
         {
            NodeView(node: extra.settings { model.session?.refresh() }, wishes: DoneWishes())
         }

         view_options
         MapCanvasHost(model: model)
         Text(model.cell_info).lineLimit(1)
         Text(model.session?.summary ?? "Open a game or a world with File > Open...")

         if let error = model.session?.error
         {
            Text("Not compiling: \(error)").foregroundColor(.red).textSelection(.enabled)
         }
      }
      .padding(Spacing.SMALL)
   }

   private var tools: some View
   {
      FlowRow(gap: Spacing.SMALL, stretches: [])
      {
         ForEach(MapPage.TOOLS, id: \.tool) { entry in
            Toggle(isOn: Binding { model.session?.extra == nil && model.session?.tool == entry.tool }
                             set: { _ in model.session?.select_tool(entry.tool) })
            {
               tool_label(entry.label, MapPage.SYMBOLS[entry.tool])
            }
            .toggleStyle(.button)
            .help("\(entry.label): \(entry.tip)")
         }

         ForEach(model.session?.extras.map(\.id) ?? [], id: \.self) { extra_button($0) }
      }
   }

   private func extra_button(_ id: String) -> some View
   {
      let extra = model.session?.extras.first { $0.id == id }

      return Toggle(isOn: Binding { model.session?.extra?.id == id } set: { _ in model.session?.select_extra(id) })
      {
         tool_label(extra?.title ?? "", MapPage.EXTRA_SYMBOLS[id])
      }
      .toggleStyle(.button)
      .help(extra?.tip ?? "")
   }

   /// A tool's symbol in the Mac layout, else its name.
   @ViewBuilder
   private func tool_label(_ name: String, _ symbol: String?) -> some View
   {
      if is_native, let symbol
      {
         Image(systemName: symbol).frame(width: MapPage.SYMBOL_WIDTH).accessibilityLabel(name)
      }
      else
      {
         Text(name)
      }
   }

   /// What is drawn over the cells.
   private var marks: some View
   {
      Picker("Show", selection: Binding { model.session?.marked?.id ?? MapPage.ATTRIBUTES }
                                    set: { model.session?.show_marks(of: $0) })
      {
         Text("Attributes").tag(MapPage.ATTRIBUTES)

         ForEach(model.session?.extras.map(\.id) ?? [], id: \.self) { id in
            Text(model.session?.extras.first { $0.id == id }?.title ?? "").tag(id)
         }
      }
      .labelsHidden()
      .frame(width: MapPage.MARKS_WIDTH)
      .help("What is drawn over the map: the attribute chosen on the attribute layer, or what lies on the cells")
   }

   private var view_options: some View
   {
      FlowRow(gap: Spacing.LARGE, stretches: [])
      {
         Toggle("Grid", isOn: $model.grid_shown)
         Toggle("Fade layers in front", isOn: Binding { model.session?.front_faded == true }
                                                  set: { model.session?.fade_front($0) })

         marks

         Picker("Zoom", selection: $model.zoom)
         {
            ForEach(ZoomLevels.ALL, id: \.self) { Text("\($0)%") }
         }
         .labelsHidden()
         .frame(width: MapPage.ZOOM_WIDTH)
      }
      .disabled(model.session == nil)
   }
}
