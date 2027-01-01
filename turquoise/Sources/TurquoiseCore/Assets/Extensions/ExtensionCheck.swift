import Foundation

/// Checks extension manifests against the game's C++ sources and against what its scripts use.
enum ExtensionCheck
{
   /// The type of the first parameter of a machine's functions.
   private static let MACHINE_TYPES = [ExtensionWords.BATTLE: "Machine", ExtensionWords.ANIMATION: "Player"]
   private static let OTHER_TYPE = "Machine"
   private static let NATIVE_PREFIX = "NATIVE_"
   private static let NATIVE_CONSTANT = try! NSRegularExpression(pattern: "\\bNATIVE_(\\w+)")
   private static let QUOTED_NAME = try! NSRegularExpression(pattern: "\"(\\w+)\"")

   private static func text(_ path: String) throws -> String { String(decoding: try Files.read(path), as: UTF8.self) }

   private static func names(_ pattern: NSRegularExpression, in text: String) -> [String]
   {
      return pattern.matches(in: text, range: NSRange(text.startIndex..., in: text)).compactMap {
         Range($0.range(at: 1), in: text).map { String(text[$0]) }
      }
   }

   /// The functions of a machine that sources define, by name, with their files.
   private static func functions(_ sources: [String], _ prefix: String, _ machine: String) throws -> [String: String]
   {
      let type = MACHINE_TYPES[machine] ?? OTHER_TYPE
      let start = "^\\s*(?:static\\s+)?void\\s+(\(NSRegularExpression.escapedPattern(for: prefix))\\w*)"
      let parameter = "\\s*\\(\\s*(?:\\[\\[\\w+\\]\\]\\s*)?(?:[\\w:]*::)?\(type)\\s*&[^;\\n]*$"
      let pattern = try NSRegularExpression(pattern: start + parameter, options: .anchorsMatchLines)
      var found: [String: String] = [:]

      for path in sources
      {
         for name in names(pattern, in: try text(path)) where found[name] == nil
         {
            found[name] = path
         }
      }

      return found
   }

   /// What manifests are missing: errors, and advice.
   static func problems(_ manifests: [ExtensionManifest], _ usage: OrderedMap<String, [String: Int]>) throws
      -> (errors: [String], warnings: [String])
   {
      let warnings = manifests.flatMap { manifest in
         manifest.operations.filter { $0.kind == .native && $0.parity == ExtensionWords.PROVEN }.map {
            "\(manifest.file_name): native \($0.name) (\($0.number)) matches its proven alias candidate: make it an " +
            "alias and remove the native"
         }
      }

      return (try manifests.flatMap(source_problems) + usage_problems(manifests, usage), warnings)
   }

   private static func source_problems(_ manifest: ExtensionManifest) throws -> [String]
   {
      let name = manifest.file_name
      let sources = try ManifestValues.items(manifest.dispatch, "sources", name).map {
         Files.join(Files.folder(of: manifest.path), $0.words)
      }

      guard !sources.isEmpty else
      {
         return []
      }

      if manifest.has_script_natives
      {
         return try script_native_problems(manifest, sources)
      }

      let prefix = manifest.dispatch.get("native_prefix", missing: "").words
      let defined = try functions(sources, prefix, manifest.machine)
      let natives = manifest.operations.filter { $0.kind == .native }
      let missing = natives.sorted { $0.id < $1.id }.filter { defined[$0.symbol] == nil }.map {
         "\(name): native \($0.name) (\($0.number)): \($0.symbol) is not defined in the sources"
      }

      let helpers = try ManifestValues.items(manifest.dispatch, "helpers", name).compactMap(\.text)
      let known = Set((natives + manifest.inner_operations.filter { $0.kind == .native }).map(\.symbol) + helpers)
      let extra = prefix.isEmpty ? [] : defined.filter { !known.contains($0.key) }.sorted { $0.key < $1.key }
      return missing + extra.map { "\(name): \($0.key) (\(Files.name(of: $0.value))) has no manifest entry" }
   }

   /// A script native is in the sources as a constant or as a quoted name exactly when the game has it.
   private static func script_native_problems(_ manifest: ExtensionManifest, _ sources: [String]) throws -> [String]
   {
      var found: Set<String> = []

      for path in sources
      {
         let text = try text(path)
         found.formUnion(names(NATIVE_CONSTANT, in: text).map { NATIVE_PREFIX + $0 })
         found.formUnion(names(QUOTED_NAME, in: text))
      }

      return manifest.operations.sorted { $0.id < $1.id }.compactMap { native in
         let symbol = native.symbol.isEmpty ? native.name : native.symbol
         let is_named = found.contains(NATIVE_PREFIX + symbol.uppercased()) || found.contains(symbol)
         let start = "\(manifest.file_name): native \(native.name) (\(native.id)) is"

         switch (native.is_implemented, is_named)
         {
            case (true, false): return "\(start) marked implemented, but no source refers to it"
            case (false, true): return "\(start) referenced in the sources, but marked not implemented"
            default: return nil
         }
      }
   }

   private static func usage_problems(_ manifests: [ExtensionManifest],
                                      _ usage: OrderedMap<String, [String: Int]>) -> [String]
   {
      return usage.entries.flatMap { key, counts in
         let own = key == ExtensionWords.ANIMATION ? AnimationOperation.GENERIC.map(\.name) : []
         let names = Set(manifests.filter { $0.key == key }.flatMap(\.operations).map(\.name) + own)

         return counts.keys.sorted().filter { !names.contains($0) }.map {
            "usage: \(key) op \(JsonText.repr($0)) is emitted by a bank but not declared"
         }
      }
   }
}
