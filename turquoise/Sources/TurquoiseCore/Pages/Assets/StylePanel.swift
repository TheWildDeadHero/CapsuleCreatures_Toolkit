/// A tab about the text box styles of the manifest: one of them is picked in a list.
class StylePanel: AssetPanel
{
   static let LIST_WIDTH = 230.0

   /// The settings of a row in a form.
   static let ROW_LENGTH = 2

   /// The picked style.
   var key: String?

   var keys: [String] { project.keys(AssetCompiler.Kind.TEXT_BOX) }

   /// The picked style's data, or nil.
   var style: JsonObject? { key.flatMap { try? TextBoxStyles.find(project, $0) } }

   func pick(_ next: String?)
   {
      key = next
      refresh()
   }

   /// Changes the picked style as one undo step.
   @discardableResult
   func edit(_ label: String, _ work: (_ key: String) throws -> Void) -> Bool
   {
      return key.map { key in change(label) { try work(key) } } ?? false
   }

   /// Nodes in rows of two, so a form of many settings stays short.
   static func pairs(_ nodes: [Node]) -> [Node]
   {
      return stride(from: 0, to: nodes.count,
                    by: ROW_LENGTH).map { .row(Array(nodes[$0..<min(nodes.count, $0 + ROW_LENGTH)])) }
   }

   /// A number that can be left out: a check box says whether it is there.
   static func optional_number(_ label: String, _ value: Int?, _ range: ClosedRange<Int>, tip: String,
                               _ set: @escaping (Int?) -> Void) -> Node
   {
      return .row(Node.check(label, value != nil) { set($0 ? range.lowerBound : nil) }.with(tip: tip),
                  Node.number("", value ?? range.lowerBound, range) { set($0) }
                     .with(key: "\(label) number", enabled: value != nil))
   }

   /// What the engine says of a style, or that all is well.
   func checks(_ style: JsonObject, _ font: CompiledFont?, keys: [String]?, fine: String) -> [Node]
   {
      let problems = TextBoxCheck.problems(style, project.source, font: font, keys: keys, workspace.window_rules)
      return problems.isEmpty ? [.label(fine)]
                              : problems.map { .label($0, $0.hasPrefix(TextBoxCheck.ERROR) ? .error : .warning) }
   }
}
