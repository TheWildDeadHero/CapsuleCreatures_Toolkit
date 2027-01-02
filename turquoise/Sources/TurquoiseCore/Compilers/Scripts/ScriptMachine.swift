/// The engine's field script machine: its commands, the words of their kinds and its constants. They come from the
/// engine's src/script/script_vm.json, so the editor always knows the language of the engine it works with.
public struct ScriptMachine
{
   /// Where the table lies in an engine checkout.
   public static let MANIFEST = "src/script/script_vm.json"

   /// The commands' names, by number.
   public let operations: [String]

   private let numbers: [String: Int]
   private let kinds: [String: [JsonObject]]
   private let constants: [String: Int]

   /// Reads the table.
   public init(_ manifest: JsonObject) throws
   {
      let listed = manifest.objects("ops").sorted { ($0.integer("id") ?? 0) < ($1.integer("id") ?? 0) }

      guard listed.enumerated().allSatisfy({ $1.integer("id") == $0 }) else
      {
         throw ManifestError("the script VM's opcodes must be numbered 0 to n - 1 without gaps")
      }

      operations = listed.map { $0.text("name") ?? "" }
      numbers = Dictionary(operations.enumerated().map { ($1, $0) }, uniquingKeysWith: { _, last in last })
      kinds = Dictionary(manifest.objects("enums").map { ($0.text("name") ?? "", $0.objects("values")) },
                         uniquingKeysWith: { _, last in last })

      let items = manifest.objects("constants").flatMap { $0.objects("items") }
      constants = Dictionary(items.map { ($0.text("name") ?? "", $0.text("value").flatMap(PythonNumber.parse) ?? 0) },
                             uniquingKeysWith: { _, last in last })
   }

   /// Reads the table of an engine checkout.
   public init(engine folder: String) throws
   {
      try self.init(JsonText.load(Files.join(folder, ScriptMachine.MANIFEST)))
   }

   /// A command's number.
   func number(of operation: String) throws -> Int
   {
      guard let number = numbers[operation] else
      {
         throw ManifestError("the script VM has no opcode \(operation)")
      }

      return number
   }

   /// The words of a kind, in the order of their values. A kind this engine lacks has none.
   func words(_ kind: String) -> [String] { kinds[kind]?.map { $0.text("word") ?? "" } ?? [] }

   /// The words of a kind with one more value of each.
   func values(_ kind: String, _ key: String) -> [String: Json]
   {
      return Dictionary(kinds[kind]?.map { ($0.text("word") ?? "", $0[key]) } ?? [], uniquingKeysWith: { _, last in last })
   }

   /// A constant's value.
   func constant(_ name: String) -> Int { constants[name] ?? 0 }
}
