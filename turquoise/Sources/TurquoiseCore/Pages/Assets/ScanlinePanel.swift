/// Effects on the screen's lines: the tables a scene writes for a display register, frame by frame, and the screen they
/// make with simple shapes. A preview: nothing of it is saved.
final class ScanlinePanel: AssetPanel
{
   enum Key
   {
      static let SCREEN = "scanline screen"
      static let TABLE = "scanline table"
      static let PLOT = "scanline plot"
   }

   private typealias Effect = ScanlineEffect

   private struct Setting
   {
      let label: String
      let field: WritableKeyPath<ScanlineEffect, Int>
      let range: ClosedRange<Int>
   }

   private static let FORM_WIDTH = 300.0
   private static let TABLE_WIDTH = 280.0
   private static let ZOOM = 2
   private static let MAX_FRAMES = 1000
   private static let FRAMES = 60

   /// The size of a layer's picture: scrolls and periods beyond it change nothing.
   private static let LAYER_SIZE = 256

   private var rules: ScanlineRules?
   private var problem: String?
   private var effect: ScanlineEffect?
   private var frame_count = FRAMES
   private var tables: [[Int]] = []

   /// The screens drawn so far.
   private var screens: [Int: PixelImage] = [:]

   private lazy var bar = FrameBar { [weak self] _ in self?.refresh() }

   override var inner_panels: [Panel] { [bar] }

   override func appear()
   {
      if rules == nil && problem == nil
      {
         do
         {
            let read = try ScanlineRules(project.engine)
            rules = read
            effect = ScanlineEffect(read)
            make_tables()
         }
         catch
         {
            problem = words(for: error)
         }
      }
   }

   override func leave()
   {
      bar.stop()
      super.leave()
   }

   private func make_tables()
   {
      if let rules, let effect
      {
         screens = [:]
         tables = effect.problems(rules).isEmpty ? effect.tables(frame_count, rules) : []
         bar.set_range(0...max(0, tables.count - 1))
      }
   }

   private func change(_ work: (inout ScanlineEffect) -> Void)
   {
      if var next = effect
      {
         work(&next)
         effect = next
         make_tables()
         refresh()
      }
   }

   private static func settings(_ source: ScanlineEffect.Source, _ rules: ScanlineRules) -> [Setting]
   {
      let (lines, byte) = (0...rules.entry_count, 0...ScanlineEffect.BYTE)
      let (layer, width) = (-LAYER_SIZE...LAYER_SIZE, -rules.width...rules.width)

      switch source
      {
         case .wave:
            return [Setting(label: "First line", field: \.start_line, range: lines),
                    Setting(label: "Line after the last", field: \.end_line, range: lines),
                    Setting(label: "Frequency", field: \.frequency, range: 1...byte.upperBound),
                    Setting(label: "Amplitude", field: \.amplitude, range: byte),
                    Setting(label: "Delay", field: \.delay, range: byte),
                    Setting(label: "Base value", field: \.base, range: layer)]

         case .ramp:
            return [Setting(label: "Period", field: \.period, range: 1...LAYER_SIZE),
                    Setting(label: "Lines a frame", field: \.speed, range: layer)]

         case .diamond:
            return [Setting(label: "First radius", field: \.radius, range: 0...rules.width),
                    Setting(label: "Radius a frame", field: \.growth, range: width)]
      }
   }

   private func form(_ effect: ScanlineEffect, _ rules: ScanlineRules) -> Node
   {
      let settings = ScanlinePanel.settings(effect.source, rules).map { setting in
         Node.number(setting.label, effect[keyPath: setting.field], setting.range) { [weak self] value in
            self?.change { $0[keyPath: setting.field] = value }
         }
      }

      let choices: [Node] = [
         .choice("Register", Effect.Register.allCases.map(\.title), effect.register.title) { [weak self] title in
            let chosen = Effect.Register.allCases.first { $0.title == title } ?? .x_scroll
            self?.change { ($0.register, $0.source) = (chosen, chosen.usual_source) }
         },
         .choice("Table", Effect.Source.allCases.map(\.title), effect.source.title) { [weak self] title in
            self?.change { $0.source = Effect.Source.allCases.first { $0.title == title } ?? .wave }
         },
      ]

      let frames = Node.number("Frames", frame_count, 1...ScanlinePanel.MAX_FRAMES) { [weak self] in
         self?.frame_count = $0
         self?.make_tables()
         self?.refresh()
      }

      return .scroll(.column(choices + settings + [frames] + effect.problems(rules).map { .label($0, .error) }))
   }

   private func screen(_ effect: ScanlineEffect, _ rules: ScanlineRules) -> PixelImage
   {
      let drawn = screens[bar.frame] ?? ScanlinePicture.screen(effect.register, tables[bar.frame], rules)
      screens[bar.frame] = drawn
      return drawn
   }

   private func table(_ entries: [Int], _ effect: ScanlineEffect, _ rules: ScanlineRules) -> Node
   {
      let rows = entries.enumerated().map { line, entry in
         [line < rules.height ? "\(line)" : "\(line) (not shown)", HexText.of(entry), effect.meaning(entry, rules)]
            .map { DataTable.Cell($0) }
      }

      let plot = ScanlinePicture.plot(entries.prefix(rules.height).map(effect.plotted))
      let titles = ["Line", "Value", "Meaning"].map { DataTable.Column($0) }
      return .split(is_horizontal: false, Node(.table(DataTable(titles, rows))).with(key: Key.TABLE, fills: true),
                    .scroll(Node(.picture(PixelPicture(plot))).with(key: Key.PLOT,
                                                               tip: "The values, a line for each of the screen")))
   }

   override func view() -> Node
   {
      guard let rules, let effect else
      {
         return .label(problem ?? "", .error)
      }

      let form = form(effect, rules).with(width: ScanlinePanel.FORM_WIDTH)

      guard tables.indices.contains(bar.frame) else
      {
         return .split(is_horizontal: true, form, Node.label("The table can't be made.", .muted).with(fills: true))
      }

      let picture = Node(.picture(PixelPicture(screen(effect, rules), zoom: ScanlinePanel.ZOOM))).with(key: Key.SCREEN)
      return Node.split(is_horizontal: true, form,
                        Node.column(Node.scroll(picture).with(fills: true), Node(.embedded(bar))).with(fills: true),
                        table(tables[bar.frame], effect,
                              rules).with(width: ScanlinePanel.TABLE_WIDTH)).with(fills: true)
   }
}
