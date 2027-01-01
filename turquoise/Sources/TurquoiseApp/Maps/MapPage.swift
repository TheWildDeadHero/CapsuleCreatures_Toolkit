import SwiftUI
import TurquoiseCore

/// The map editor: the maps on the left, the map and its tools in the middle, the layers and the palette on the right.
struct MapPage: View
{
   private static let LIST_WIDTH: CGFloat = 220
   private static let SIDE_WIDTH: CGFloat = 320
   private static let SMALLEST_LIST: CGFloat = 160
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

   private static let ATTRIBUTES = "attributes"
   private static let MARKS_WIDTH: CGFloat = 150

   @EnvironmentObject private var model: StudioModel

   var body: some View
   {
      HSplitView
      {
         MapTree(model: model)
            .frame(minWidth: MapPage.SMALLEST_LIST, idealWidth: MapPage.LIST_WIDTH, maxHeight: .infinity)

         middle
            .frame(minWidth: MapPage.SMALLEST_MAP, maxWidth: .infinity, maxHeight: .infinity)
            .layoutPriority(1)

         MapSidePane(model: model)
            .frame(minWidth: MapPage.SMALLEST_SIDE, idealWidth: MapPage.SIDE_WIDTH, maxHeight: .infinity)
      }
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
      ScrollView(.horizontal, showsIndicators: false)
      {
         HStack(spacing: Spacing.SMALL)
         {
            ForEach(MapPage.TOOLS, id: \.tool) { entry in
               Toggle(entry.label, isOn: Binding { model.session?.extra == nil && model.session?.tool == entry.tool }
                                             set: { _ in model.session?.select_tool(entry.tool) })
                  .toggleStyle(.button)
                  .help(entry.tip)
            }

            ForEach(model.session?.extras.map(\.id) ?? [], id: \.self) { extra_button($0) }
         }
      }
   }

   private func extra_button(_ id: String) -> some View
   {
      let extra = model.session?.extras.first { $0.id == id }

      return Toggle(extra?.title ?? "", isOn: Binding { model.session?.extra?.id == id }
                                                  set: { _ in model.session?.select_extra(id) })
         .toggleStyle(.button)
         .help(extra?.tip ?? "")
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
      HStack(spacing: Spacing.LARGE)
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
