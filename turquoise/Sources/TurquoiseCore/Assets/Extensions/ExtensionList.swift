import Foundation

/// An operation as the list of a game's extensions shows it.
struct ExtensionRow
{
   let manifest: ExtensionManifest
   let operation: ExtensionOperation

   /// How often scripts use it, or nil when no record says.
   let uses: Int?

   /// The bytes of its function, or nil when unknown.
   let bytes: Int?

   /// The bytes of all code of its owner, for a native of the script machine, whose own can't be told apart.
   let owner_bytes: Int?

   var table: String { manifest.key }
   var kind: ExtensionWords.Kind { operation.kind }

   /// Whether the game has it, for a native of the script machine.
   var is_implemented: Bool? { manifest.has_script_natives ? operation.is_implemented : nil }

   /// When a native of the script machine is planned, or empty.
   var milestone: String
   {
      let named = operation.source["milestone"]
      return manifest.has_script_natives && named.is_truthy ? named.words : ""
   }

   /// Its operands, each like "target: code".
   var operands: [String] { operation.operands.map { "\($0.name.words): \($0.type)" } }

   /// Its steps, each in one line.
   var steps: [String]
   {
      return operation.steps.compactMap(\.object).map { step in
         let extra = ["width", "alu", "when"].filter(step.has).map { " \($0) \(step[$0].words)" }.joined()
         let arguments = step.child("args")?.entries.map { "\($0)=\($1.text ?? JsonText.format_flat($1))" } ?? []
         return "\(step["op"].words)\(extra): \(arguments.joined(separator: ", "))"
      }
   }
}

/// How far a table's operations are made of steps instead of functions.
struct ExtensionProgress
{
   private static let PERCENT = 100

   let table: String
   let rows: [ExtensionRow]

   /// Operations no script uses, or nil when no record says.
   let unused: Int?

   func count(_ kind: ExtensionWords.Kind) -> Int { rows.filter { $0.kind == kind }.count }

   var alias_percent: Int { rows.isEmpty ? 0 : count(.alias) * ExtensionProgress.PERCENT / rows.count }

   /// Natives that are known to do what their alias would.
   var proven: Int
   {
      return rows.filter { $0.kind == .native && $0.operation.parity == ExtensionWords.PROVEN }.count
   }
}

/// A game's extension manifests read together with what its build knows of them.
struct ExtensionList
{
   /// Natives of the script machine that have the same kind of reason.
   struct NativeClass: Equatable
   {
      let name: String
      let natives: Int
      let uses: Int
   }

   /// The kinds of reasons, by how they start.
   private static let CLASSES = [("game-specific", "Game-specific rules"),
                                 ("implemented natively", "Implemented, not converted"),
                                 ("waits for", "Waiting for a feature"), ("stand-in", "Stand-ins"),
                                 ("not implemented", NOT_IMPLEMENTED), ("unclassified", "Unclassified")]
   private static let NOT_IMPLEMENTED = "Not implemented"
   private static let OTHER_CLASS = "Other"

   private static let NATIVES_FILE = "natives_vm_ext.json"
   private static let USAGE_FILE = "scripts_usage.json"
   private static let SAMPLES = "tests/data/vm_ext/"

   /// The files it was read from.
   struct Sources: Equatable
   {
      var manifests: [String]
      var usage: [String] = []
      var sizes: String?
   }

   let sources: Sources
   private(set) var rows: [ExtensionRow] = []
   let errors: [String]
   let warnings: [String]
   private let usage: OrderedMap<String, [String: Int]>

   init(_ sources: Sources) throws
   {
      self.sources = sources
      let manifests = try ExtensionManifest.load_all(sources.manifests)
      usage = try ExtensionRecords.usage(sources.usage)
      let sizes = try sources.sizes.map { try ExtensionRecords.Sizes($0) } ?? ExtensionRecords.Sizes()
      (errors, warnings) = try ExtensionCheck.problems(manifests, usage)

      for manifest in manifests
      {
         let counts = usage[manifest.key]

         rows += try manifest.operations.sorted { $0.id < $1.id }.map { operation in
            let own_count = manifest.has_script_natives ? operation.source.integer("uses") : nil
            let has_own_size = operation.kind == .native && !manifest.has_script_natives
            let has_owner_size = manifest.has_script_natives && !sizes.namespaces.isEmpty

            return ExtensionRow(manifest: manifest, operation: operation,
                                uses: counts.map { $0[operation.name] ?? 0 } ?? own_count,
                                bytes: has_own_size ? sizes.functions[operation.symbol] : nil,
                                owner_bytes: has_owner_size ? try sizes.bytes(of: operation.owner, manifest) : nil)
         }
      }
   }

   /// The tables, in the manifests' order.
   var tables: [String] { rows.map(\.table).distinct() }

   var progress: [ExtensionProgress]
   {
      return tables.map { table in
         let rows = rows.filter { $0.table == table }
         return ExtensionProgress(table: table, rows: rows,
                                  unused: usage.contains(table) ? rows.filter { $0.uses == 0 }.count : nil)
      }
   }

   /// What a reason belongs to.
   static func class_name(_ reason: String) -> String
   {
      return CLASSES.first { reason.hasPrefix($0.0) }?.1 ?? OTHER_CLASS
   }

   /// The script machine's natives by their reasons, those not implemented also by when they are planned.
   var native_classes: [NativeClass]
   {
      let natives = rows.filter { $0.kind == .native && $0.is_implemented != nil }
      let order = ExtensionList.CLASSES.map(\.1) + [ExtensionList.OTHER_CLASS]

      let groups = Dictionary(grouping: natives) { row in
         let name = ExtensionList.class_name(row.operation.reason)
         let is_split = name == ExtensionList.NOT_IMPLEMENTED && !row.milestone.isEmpty
         return is_split ? "\(name) (\(row.milestone))" : name
      }

      return order.flatMap { name in
         groups.keys.filter { $0 == name || $0.hasPrefix(name + " (") }.sorted().map { key in
            NativeClass(name: key, natives: groups[key]?.count ?? 0,
                        uses: groups[key]?.reduce(0) { $0 + ($1.uses ?? 0) } ?? 0)
         }
      }
   }

   /// The rows of a table (nil: all) and some kinds with a text in their name or reason.
   func rows(_ table: String?, _ kinds: [ExtensionWords.Kind], containing text: String) -> [ExtensionRow]
   {
      let wanted = text.lowercased()

      return rows.filter { row in
         (table == nil || row.table == table) && kinds.contains(row.kind) &&
         (wanted.isEmpty || [row.operation.name, row.operation.reason].contains { $0.lowercased().contains(wanted) })
      }
   }

   /// The natives with their owners, sizes and reasons as text, to paste elsewhere.
   var report: String
   {
      let tables = progress.map { table -> String in
         let generic = table.count(.generic)
         return "\(table.table): \(table.rows.count) ops, " + (generic > 0 ? "\(generic) generic, " : "") +
                "\(table.count(.alias)) aliases (\(table.alias_percent)%), \(table.count(.native)) natives" +
                (table.unused.map { ", \($0) unused" } ?? "")
      }

      let classes = native_classes.map { "\($0.name): \($0.natives) natives, \($0.uses) uses" }

      let natives = rows.filter { $0.kind == .native }.map { row in
         let size = (row.bytes ?? row.owner_bytes).map { "\($0) B" } ?? "-"
         return [row.table, row.operation.number, row.operation.name, row.operation.owner, size, row.operation.reason]
            .joined(separator: "\t")
      }

      return (tables + classes + natives).joined(separator: "\n") + "\n"
   }

   // -- where they are -----------------------------------------------------------------------------------------------

   /// The engine's example of a battle machine's extensions.
   static func sample(_ engine: String) -> Sources
   {
      return Sources(manifests: [Files.join(engine, "apps/sandbox_battle_vm/data/sandbox_vm_ext.json")])
   }

   /// The engine's script machine with its example of natives.
   static func script_sample(_ engine: String) -> Sources
   {
      return Sources(manifests: [ScriptMachine.MANIFEST, SAMPLES + "script_natives_vm_ext.json"]
                        .map { Files.join(engine, $0) },
                     usage: [Files.join(engine, SAMPLES + "script_usage.json")])
   }

   /// The first file of a name in a folder or below it.
   private static func first(_ name: String, in folder: String) -> String?
   {
      let found = FileManager.default.enumerator(atPath: folder)?.compactMap { $0 as? String } ?? []
      let paths = found.filter { Files.name(of: $0) == name }.map { $0.split(separator: "/").map(String.init) }
      return paths.min { $0.lexicographicallyPrecedes($1) }.map { Files.join(folder, $0.joined(separator: "/")) }
   }

   /// The script machine with a game's natives and their usage, looked for in folders; nil when there are none.
   static func game(_ engine: String, in folders: [String]) -> Sources?
   {
      return folders.lazy.compactMap { first(NATIVES_FILE, in: $0) }.first.map { natives in
         Sources(manifests: [Files.join(engine, ScriptMachine.MANIFEST), natives],
                 usage: Array(folders.compactMap { first(USAGE_FILE, in: $0) }.prefix(1)))
      }
   }
}
