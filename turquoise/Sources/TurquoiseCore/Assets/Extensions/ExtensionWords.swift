/// The words of the engine's extension manifests: machines, operand types and the steps an alias is made of.
enum ExtensionWords
{
   static let SCHEMA = "capsule.vm-ext/1"
   static let USAGE_SCHEMA = "capsule.vm-usage/1"

   /// The record the script compiler writes, and the tables its categories count.
   static let SCRIPT_USAGE_SCHEMA = "capsule.usage/1"
   static let SCRIPT_USAGE_TABLES = [("script.op", "script"), ("script.native", "script:native")]

   static let SCRIPT = "script"
   static let BATTLE = "battle"
   static let ANIMATION = "anim"
   static let MACHINES = [SCRIPT, BATTLE, ANIMATION, "effect", "seq", "screen-task"]

   /// The table of a machine with only one, and the one of the script machine's native functions.
   static let MAIN_TABLE = "main"
   static let NATIVE_TABLE = "native"

   private static let MAX_OPCODE = 0xFF
   private static let MAX_NATIVE = 0xFFFF

   static let PENDING = "pending"
   static let PROVEN = "proven"
   static let PARITIES = [PENDING, PROVEN]

   /// What an operation is: the machine's own, a sequence of its steps, or a function of the game.
   enum Kind: String, CaseIterable
   {
      case generic, alias, native

      static let LISTED = allCases.map(\.rawValue).joined(separator: ", ")
   }

   /// What a step argument takes an operand as.
   enum Argument
   {
      case number, code, reference
   }

   /// A type of operand.
   struct OperandType
   {
      /// Its bytes; 0 when they vary.
      let bytes: Int

      /// Its letter in an animation script's signature.
      let letter: String

      /// What a step may take it as, or nil when none can.
      let argument: Argument?
   }

   static let ARGUMENT_LIST = "args"

   static let OPERANDS: [String: OperandType] = [
      "u8": OperandType(bytes: 1, letter: "b", argument: .number),
      "s8": OperandType(bytes: 1, letter: "c", argument: .number),
      "u16": OperandType(bytes: 2, letter: "h", argument: .number),
      "s16": OperandType(bytes: 2, letter: "s", argument: .number),
      "u32": OperandType(bytes: 4, letter: "w", argument: .number),
      "code": OperandType(bytes: 4, letter: "a", argument: .code),
      "ref": OperandType(bytes: 4, letter: "w", argument: .reference),
      "battler": OperandType(bytes: 1, letter: "b", argument: .number),
      "string": OperandType(bytes: 2, letter: "h", argument: .number),
      "template": OperandType(bytes: 2, letter: "T", argument: nil),
      "task": OperandType(bytes: 2, letter: "K", argument: nil),
      "sound_task": OperandType(bytes: 2, letter: "S", argument: nil),
      "callback": OperandType(bytes: 2, letter: "C", argument: nil),
      "data": OperandType(bytes: 2, letter: "D", argument: nil),
      ARGUMENT_LIST: OperandType(bytes: 0, letter: "v", argument: nil),
   ]

   /// A field that chooses how a step works.
   struct Mode
   {
      let key: String
      let words: [String]

      static let ALU = Mode(key: "alu", words: ["set", "add", "sub", "or", "bic"])
      static let WHEN = Mode(key: "when", words: ["equal", "not_equal"])
   }

   /// A step the machines can run.
   struct Step
   {
      let parameters: [String]
      var has_width = false
      var mode: Mode?

      /// Whether only the battle machine runs it.
      var is_battle_only = false
   }

   static let STEPS: [String: Step] = [
      "nop": Step(parameters: []),
      "jump": Step(parameters: ["target"]),
      "jump_if": Step(parameters: ["compare", "ref", "value", "target"], has_width: true),
      "jump_if_bytes": Step(parameters: ["a", "b", "size", "target"], mode: .WHEN),
      "call": Step(parameters: ["target"], is_battle_only: true),
      "return": Step(parameters: [], is_battle_only: true),
      "end": Step(parameters: [], is_battle_only: true),
      "yield": Step(parameters: []),
      "pause": Step(parameters: ["frames"], is_battle_only: true),
      "pause_if_set": Step(parameters: ["flag", "frames"], is_battle_only: true),
      "wait_until": Step(parameters: ["compare", "ref", "value"], has_width: true),
      "hold": Step(parameters: []),
      "modify": Step(parameters: ["ref", "value"], has_width: true, mode: .ALU),
      "copy": Step(parameters: ["dest", "src", "size"]),
   ]

   static let WIDTHS = [1, 2, 4]
   static let COMPARE = "compare"
   static let COMPARES = ["equal", "not_equal", "greater", "less", "common_bits", "no_common_bits"]
   static let REFERENCE_PARAMETERS = ["ref", "flag", "a", "b", "dest", "src"]
   static let CODE_PARAMETERS = ["target"]

   /// A table's name in lists and usage records.
   static func table_key(_ machine: String, _ table: String) -> String
   {
      return table == MAIN_TABLE ? machine : "\(machine):\(table)"
   }

   /// The largest number an operation of a table can have.
   static func most(_ machine: String, _ table: String) -> Int
   {
      return machine == SCRIPT && table == NATIVE_TABLE ? MAX_NATIVE : MAX_OPCODE
   }
}

/// The battle machine's references: a kind, a number and an offset in one value.
enum MachineReference
{
   private static let KINDS = ["code", "variable", "table", "value"]
   private static let WITHOUT_OFFSET = [0, 3]
   private static let KIND_SHIFT = 28
   private static let MAX_ID = 0xFFF
   private static let MAX_OFFSET = 0xFFFF

   /// Checks a reference written as {kind, id, offset}.
   static func check(_ fields: JsonObject, _ where_: String) throws
   {
      let kind = fields.get("kind", missing: "variable")

      guard let number = kind.text.map({ KINDS.firstIndex(of: $0) }) ?? ManifestValues.whole(kind),
            let id = ManifestValues.whole(fields.get("id", missing: 0)),
            let offset = ManifestValues.whole(fields.get("offset", missing: 0)) else
      {
         throw ManifestError("\(where_): \(JsonText.repr(.object(fields))) is no reference")
      }

      if WITHOUT_OFFSET.contains(number)
      {
         guard (0..<1 << KIND_SHIFT).contains(id) else
         {
            throw ManifestError("reference payload \(id) out of range")
         }
      }
      else if !(0...MAX_ID).contains(id) || !(0...MAX_OFFSET).contains(offset)
      {
         throw ManifestError("reference id \(id) or offset \(offset) out of range")
      }
   }
}
