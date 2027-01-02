import Foundation

/// Reads what a build leaves beside a game's extensions: how often each operation is used, and how large its code is.
enum ExtensionRecords
{
   private static let COLUMNS = 4
   private static let CODE_TYPES = ["t", "w"]
   private static let ANONYMOUS = "(anonymous namespace)"

   /// How often scripts use each operation, by table. Records of the same table add up.
   static func usage(_ paths: [String]) throws -> OrderedMap<String, [String: Int]>
   {
      var usage = OrderedMap<String, [String: Int]>()

      func add(_ key: String, _ counts: JsonObject, _ where_: String) throws
      {
         var sums = usage[key] ?? [:]

         for (name, count) in counts.entries
         {
            sums[name, default: 0] += try ManifestValues.number(count, "\(where_): \(name)")
         }

         usage[key] = sums
      }

      for path in paths
      {
         let record = try JsonText.load(path)
         let name = Files.name(of: path)

         switch record.text("schema")
         {
            case ExtensionWords.SCRIPT_USAGE_SCHEMA:
               let used = try ManifestValues.child(record, "used", name)

               for (category, key) in ExtensionWords.SCRIPT_USAGE_TABLES
               {
                  try add(key, ManifestValues.child(used, category, name), name)
               }

            case ExtensionWords.USAGE_SCHEMA:
               guard record.has("vm") else
               {
                  throw ManifestError("\(name): the record names no vm")
               }

               guard record["vm"].array == nil, record["vm"].object == nil else
               {
                  throw ManifestError("\(name): vm: \(JsonText.repr(record["vm"])) is no name")
               }

               let table = record.get("table", missing: .string(ExtensionWords.MAIN_TABLE)).words
               try add(ExtensionWords.table_key(record["vm"].words, table), ManifestValues.child(record, "ops", name),
                       name)

            default:
               throw ManifestError("\(name): schema must be \(ExtensionWords.USAGE_SCHEMA) or " +
                                   ExtensionWords.SCRIPT_USAGE_SCHEMA)
         }
      }

      return usage
   }

   /// Bytes of code, by function name and by namespace.
   struct Sizes
   {
      var functions: [String: Int] = [:]
      var namespaces: [String: Int] = [:]

      init() {}

      /// Reads a listing of `nm -S -C`: address, size, type and name in a row.
      init(_ path: String) throws
      {
         let text = String(decoding: try Files.read(path), as: UTF8.self)

         for line in text.split(whereSeparator: \.isNewline)
         {
            let columns = line.split(maxSplits: COLUMNS - 1, whereSeparator: \.isWhitespace).map(String.init)

            guard columns.count == COLUMNS, CODE_TYPES.contains(columns[2].lowercased()) else
            {
               continue
            }

            guard let bytes = HexText.read(columns[1]) else
            {
               throw ManifestError("\(Files.name(of: path)): \(JsonText.repr(columns[1])) is no size")
            }

            let parts = Sizes.path(String(columns[3].drop(while: \.isWhitespace)))
            let name = parts.last?.split(separator: ".", omittingEmptySubsequences: false).first.map(String.init) ?? ""
            functions[name, default: 0] += bytes
            namespaces[parts.dropLast().filter { $0 != ANONYMOUS }.joined(separator: "::"), default: 0] += bytes
         }
      }

      /// A function's namespaces and its name, without its parameters.
      private static func path(_ function: String) -> [String]
      {
         // The parenthesis of an anonymous namespace is none of the parameters'.
         var name = ""
         var rest = Substring(function)

         while let start = rest.firstIndex(of: "("), rest[start...].hasPrefix(ANONYMOUS)
         {
            let end = rest.index(start, offsetBy: ANONYMOUS.count)
            name += rest[..<end]
            rest = rest[end...]
         }

         name += rest.prefix { $0 != "(" }
         return name.components(separatedBy: "::")
      }

      /// The code of an owner, or nil when the manifest names no namespace of theirs.
      func bytes(of owner: String, _ manifest: ExtensionManifest) throws -> Int?
      {
         let owners = try ManifestValues.child(manifest.dispatch, "owners", manifest.file_name)

         guard owners[owner].is_truthy else
         {
            return nil
         }

         let roots = try owners.text(owner).map { [$0] } ?? ManifestValues.items(owners, owner,
                                                                                 manifest.file_name).map(\.words)

         return namespaces.filter { name, _ in roots.contains { name == $0 || name.hasPrefix($0 + "::") } }
            .values.reduce(0, +)
      }
   }
}
