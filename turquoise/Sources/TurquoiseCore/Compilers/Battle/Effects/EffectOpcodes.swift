/// The instructions of compiled effect code (the engine's tools/effect_compiler.py, OPS).
public enum EffectOpcodes
{
   /// A kind of operand.
   enum Operand: String
   {
      case i8, i16, i32
      case local = "l", offset = "off", set, subject = "subj", program = "prog", ref, arg, kind, id, role, elem
      case count = "n", flags, text, mode

      /// Its bytes.
      var size: Int
      {
         switch self
         {
            case .i16, .offset, .program, .text:
               return EffectOpcodes.WORD_BYTES

            case .i32:
               return EffectOpcodes.LONG_BYTES

            default:
               return 1
         }
      }

      var is_signed: Bool { [.i8, .i16, .i32].contains(self) }
   }

   /// An instruction: its operands and how many values it takes from the stack and leaves there.
   struct Operation
   {
      let name: String
      let operands: [Operand]
      let pops: Int
      let pushes: Int

      init(_ name: String, _ operands: [Operand], _ pops: Int, _ pushes: Int)
      {
         self.name = name
         self.operands = operands
         self.pops = pops
         self.pushes = pushes
      }
   }

   private static let WORD_BYTES = 2
   private static let LONG_BYTES = 4

   /// Instructions that end a run.
   static let TERMINAL: Set = ["End", "Ret", "Stop", "Fail", "Immune", "Block"]

   /// Every instruction, in the order of their numbers.
   static let OPERATIONS: [Operation] = [
      .init("End", [], 0, 0), .init("Push8", [.i8], 0, 1), .init("Push16", [.i16], 0, 1),
      .init("Push32", [.i32], 0, 1), .init("Dup", [], 1, 2), .init("Drop", [], 1, 0), .init("Swap", [], 2, 2),
      .init("Load", [.local], 0, 1), .init("Store", [.local], 1, 0), .init("Add", [], 2, 1), .init("Sub", [], 2, 1),
      .init("Mul", [], 2, 1), .init("Div", [], 2, 1), .init("Mod", [], 2, 1), .init("Neg", [], 1, 1),
      .init("Abs", [], 1, 1), .init("Min", [], 2, 1), .init("Max", [], 2, 1), .init("Clamp", [], 3, 1),
      .init("MulQ8", [], 2, 1), .init("Shl", [], 2, 1), .init("Shr", [], 2, 1), .init("Pick", [.count], 1, 1),
      .init("Eq", [], 2, 1), .init("Ne", [], 2, 1), .init("Lt", [], 2, 1), .init("Le", [], 2, 1),
      .init("Gt", [], 2, 1), .init("Ge", [], 2, 1), .init("Not", [], 1, 1), .init("Jmp", [.offset], 0, 0),
      .init("Jz", [.offset], 1, 0), .init("Jnz", [.offset], 1, 0), .init("Loop", [.local, .offset], 0, 0),
      .init("ForEach", [.set, .subject, .local, .offset], 0, 0), .init("Next", [.local, .offset], 0, 0),
      .init("Call", [.program], 0, 0), .init("Ret", [], 0, 0), .init("Yield", [], 0, 0), .init("Stop", [], 0, 0),
      .init("Fail", [], 0, 0), .init("Get", [.ref, .subject, .arg], 0, 1), .init("Has", [.kind, .subject, .id], 0, 1),
      .init("Subj", [.subject], 0, 1), .init("RoleGet", [.subject, .role, .elem], 0, 1),
      .init("Set", [.ref, .subject, .arg], 1, 0), .init("RoleSet", [.subject, .role, .elem], 1, 0),
      .init("Rand", [], 1, 1), .init("Between", [], 2, 1), .init("Chance", [], 2, 1), .init("Damage", [], 0, 1),
      .init("DamageHp", [.subject, .flags], 1, 1), .init("SelfHit", [.subject], 1, 0), .init("Heal", [.subject], 1, 0),
      .init("Inflict", [.subject, .id, .flags], 0, 1), .init("Cure", [.subject, .flags], 0, 0),
      .init("Stage", [.subject, .id], 1, 1), .init("VolOn", [.subject, .id], 1, 0),
      .init("VolOff", [.subject, .id], 0, 0), .init("SideOn", [.subject, .id, .flags], 1, 0),
      .init("SideOff", [.subject, .id], 0, 0), .init("FieldOn", [.id], 1, 0), .init("FieldOff", [.id], 0, 0),
      .init("Weather", [.id], 1, 0), .init("Switch", [.subject, .mode], 1, 0), .init("Lock", [.subject, .flags], 0, 0),
      .init("Unlock", [.subject], 0, 0), .init("UseMove", [.subject], 1, 0), .init("SetTarget", [], 1, 0),
      .init("Credit", [], 1, 0), .init("ConsumeItem", [.subject], 0, 0), .init("SetItem", [.subject], 1, 0),
      .init("SetPassive", [.subject], 1, 0), .init("SetTypes", [.subject, .count], 0, 0),
      .init("Modify", [.mode], 1, 0), .init("Immune", [], 1, 0), .init("Block", [.text], 0, 0),
      .init("Text", [.text], 0, 0), .init("Say", [.id], 0, 0), .init("Announce", [], 0, 0), .init("Cue", [.id], 0, 0),
      .init("Ask", [.kind, .subject], 0, 1), .init("SayAt", [.id, .subject, .subject], 1, 0),
      .init("Restore", [.subject, .id, .flags], 1, 1), .init("Raise", [.subject, .id, .flags], 1, 1),
      .init("Odds", [], 4, 1), .init("ResetStages", [.subject], 0, 1), .init("Delay", [.subject], 2, 1),
      .init("Reward", [], 1, 0), .init("EndBattle", [], 0, 0), .init("Teach", [.subject], 1, 1),
      .init("CallMove", [.subject, .id], 1, 0), .init("DelayHit", [.subject, .id], 1, 1), .init("Absorb", [], 0, 0),
      .init("Recruit", [.subject], 1, 1), .init("Form", [.subject, .id], 0, 1), .init("Transform", [.subject], 0, 1),
      .init("Train", [.subject, .id], 1, 1), .init("Encounter", [.mode, .id], 3, 0), .init("FieldEffect", [.id], 1, 1),
      .init("Inherit", [.subject, .role, .mode], 2, 1), .init("RecruitRate", [.subject], 2, 1),
      .init("TransformsWith", [.subject], 1, 1), .init("KeepItem", [], 0, 0),
   ]

   private static let NUMBERS = Dictionary(uniqueKeysWithValues: OPERATIONS.enumerated().map { ($1.name, $0) })

   /// An instruction's number.
   static func number(_ name: String) -> Int { NUMBERS[name]! }

   /// An instruction by name.
   static func operation(_ name: String) -> Operation { OPERATIONS[number(name)] }
}
