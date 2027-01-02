import Foundation

/// The declarations of a game's scripts, with where they are.
public struct ScriptOutline
{
   /// What can be declared, in the outline's order; and the override sets, which the world declares.
   public enum Kind: String, CaseIterable
   {
      case script, flag, variable = "var", constant = "const", native, map, movement, mart, step
      case override_set = "override"

      public var heading: String
      {
         switch self
         {
            case .script: return "Scripts"
            case .flag: return "Flags"
            case .variable: return "Variables"
            case .constant: return "Constants"
            case .native: return "Natives"
            case .map: return "Maps"
            case .movement: return "Movements"
            case .mart: return "Marts"
            case .step: return "Route steps"
            case .override_set: return "Override sets"
         }
      }

      /// The kinds scripts declare.
      public static let DECLARED = allCases.filter { $0 != .override_set }
   }

   public struct Item: Equatable
   {
      public let name: String

      /// The source and the line, from 1.
      public let file: String
      public let line: Int

      /// Its type, range, parameters or triggers in short.
      public let detail: String
   }

   public private(set) var items: [Kind: [Item]] = [:]

   private static let ARROW = "->"

   /// Nothing is declared.
   init() {}

   /// Reads what a compiler found, also when there are errors.
   /// - Parameter sources: the sources by path; the conditions of triggers are read from them.
   init(_ made: ScriptCompiler, _ sources: [String: String])
   {
      let steps = made.route_steps.keys
      add(.script, made.scripts) { _, _ in "" }
      add(.flag, made.flags) { _, node in node.text("lifetime") ?? "" }
      add(.variable, made.variables) { _, node in
         let range = node["lo"].is_null ? "" : " \(SequenceValue.shown(node["lo"]))..\(SequenceValue.shown(node["hi"]))"
         return "\(node.text("type") ?? "") \(node.text("lifetime") ?? "")\(range)"
      }
      add(.constant, made.constants) { _, node in SequenceValue.shown(node["value"]) }
      add(.native, made.natives) { _, node in
         "(\(node.texts("params").joined(separator: ", ")))" + (node["returns"].flag == true ? " -> value" : "") +
         (node["waits"].flag == true ? " waits" : "")
      }
      add(.map, made.maps) { _, node in
         let lines = (sources[node.text("file") ?? ""] ?? "").split(separator: "\n", omittingEmptySubsequences: false)
         return node.objects("entries").map { ScriptOutline.trigger($0, lines) }.joined(separator: ", ")
      }
      add(.movement, made.movements) { _, node in "\(node.array("steps")?.count ?? 0) steps" }
      add(.mart, made.marts) { _, node in "\(node.array("items")?.count ?? 0) items" }
      add(.step, made.route_steps) { name, _ in "id \(steps.firstIndex(of: name) ?? 0)" }
   }

   private mutating func add(_ kind: Kind, _ found: OrderedMap<String, ScriptNode>,
                             _ detail: (String, ScriptNode) -> String)
   {
      let listed = found.entries.map { name, node in
         Item(name: name, file: node.text("file") ?? "", line: node.integer("line") ?? 0, detail: detail(name, node))
      }

      // In the order of the sources. Equal places keep the order they were declared in.
      items[kind] = listed.enumerated().sorted {
         ($0.element.file, $0.element.line, $0.offset) < ($1.element.file, $1.element.line, $1.offset)
      }.map(\.element)
   }

   /// A trigger in short: its kind, its condition as the source has it, and its script.
   private static func trigger(_ entry: ScriptNode, _ lines: [Substring]) -> String
   {
      let kind = entry.text("kind") ?? ""
      var condition = ""

      if !entry["cond"].is_null, let number = entry.integer("line"), lines.indices.contains(number - 1),
         let start = lines[number - 1].range(of: kind)?.upperBound,
         let end = lines[number - 1][start...].range(of: ARROW)?.lowerBound
      {
         condition = " " + lines[number - 1][start..<end].trimmingCharacters(in: .whitespaces)
      }

      return "\(kind)\(condition) \(ARROW) \(entry.text("script") ?? "")"
   }

   /// The names of a kind, in the order they were declared.
   public func names(_ kind: Kind) -> [String] { items[kind]?.map(\.name) ?? [] }

   /// Where a name is declared, or nil.
   public func find(_ name: String) -> (kind: Kind, item: Item)?
   {
      for kind in Kind.DECLARED
      {
         if let item = items[kind]?.first(where: { $0.name == name })
         {
            return (kind, item)
         }
      }

      return nil
   }
}
