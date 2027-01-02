extension Node
{
   /// Most names a list of boxes shows before it scrolls, and the height of one.
   private static let MAX_TICK_ROWS = 4
   private static let TICK_ROW_HEIGHT = 24.0
   private static let TICK_FRAME = 6.0

   /// A short list of names with a box each; its key is its label.
   /// - Parameters:
   ///   - names: the names that may be ticked; a ticked one that is none of them is shown all the same.
   ///   - set: called with the ticked names, in the list's order.
   static func ticks(_ label: String, _ names: [String], _ ticked: [String], tip: String? = nil,
                     enabled: Bool = true, _ set: @escaping ([String]) -> Void) -> Node
   {
      let shown = names + ticked.filter { !names.contains($0) }
      let entries = shown.map { ListEntry($0, $0, ticked: ticked.contains($0)) }
      let list = EntryList(entries, selected: nil, tick: { name, is_on in
         set(shown.filter { $0 == name ? is_on : ticked.contains($0) })
      }) { _ in }
      let rows = Double(max(1, min(shown.count, MAX_TICK_ROWS)))

      return .row(.label(label).with(tip: tip),
                  Node(.list(list)).with(key: label, tip: tip, enabled: enabled, fills: true,
                                         height: rows * TICK_ROW_HEIGHT + TICK_FRAME))
   }

   /// The control with a remark when it shows the engine's own value.
   func marked(default is_default: Bool) -> Node
   {
      guard is_default else
      {
         return self
      }

      return .row(with(tip: tip ?? "engine default (the manifest leaves it out)", fills: true),
                  .label("engine default", .muted))
   }
}
