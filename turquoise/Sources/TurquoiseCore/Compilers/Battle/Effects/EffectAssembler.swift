/// The code of one program while it is written: its jumps and locals are filled in later.
struct EffectAssembler
{
   static let LOCAL_SUBJECT = 0x10
   static let SUBJECT_MASK = 0x7F
   private static let BYTE_BITS = 8

   private(set) var code: [UInt8] = []

   /// Where each label is, once it is placed.
   private var labels: [Int?] = []

   /// The jumps to fill in: their place in the code and their label.
   private var jumps: [(place: Int, label: Int)] = []

   /// The bytes that hold a local's number.
   private(set) var locals: [Int] = []

   /// An instruction read back from code.
   struct Instruction
   {
      let place: Int
      let operation: EffectOpcodes.Operation
      let values: [Int]
   }

   mutating func label() -> Int
   {
      labels.append(nil)
      return labels.count - 1
   }

   mutating func place(_ label: Int) { labels[label] = code.count }

   /// Adds an instruction. A jump goes to a label, or to a place given as its last operand.
   mutating func emit(_ name: String, _ operands: Int..., target: Int? = nil)
   {
      let number = EffectOpcodes.number(name)
      var values = operands[...]
      code.append(UInt8(number))

      for operand in EffectOpcodes.OPERATIONS[number].operands
      {
         if operand == .offset, let target
         {
            jumps.append((code.count, target))
            code += [0, 0]
            continue
         }

         let value = values.removeFirst()

         if operand == .local || operand == .subject && EffectAssembler.is_local(value)
         {
            locals.append(code.count)
         }

         write(value, operand.size)
      }
   }

   private static func is_local(_ subject: Int) -> Bool
   {
      return (LOCAL_SUBJECT..<LOCAL_SUBJECT + EffectLanguage.EFFECT_LOCALS).contains(subject & SUBJECT_MASK)
   }

   private mutating func write(_ value: Int, _ size: Int)
   {
      for index in 0..<size
      {
         code.append(UInt8(truncatingIfNeeded: value >> (index * EffectAssembler.BYTE_BITS)))
      }
   }

   /// Pushes a number in the fewest bytes.
   mutating func push(_ given: Int)
   {
      let value = EffectLanguage.saturated(given)
      let range = ValueRange(value, value)
      emit(EffectLanguage.INT8.holds(range) ? "Push8" : EffectLanguage.INT16.holds(range) ? "Push16" : "Push32", value)
   }

   /// The code with its jumps filled in.
   func finished() -> [UInt8]
   {
      var made = code

      for jump in jumps
      {
         let target = labels[jump.label]!
         made[jump.place] = UInt8(truncatingIfNeeded: target)
         made[jump.place + 1] = UInt8(truncatingIfNeeded: target >> EffectAssembler.BYTE_BITS)
      }

      return made
   }

   // -- reading code back --------------------------------------------------------------------------------------------

   /// The instructions of a program.
   static func instructions(_ code: [UInt8]) -> [Instruction]
   {
      var found: [Instruction] = []
      var at = 0

      while at < code.count
      {
         let place = at
         let operation = EffectOpcodes.OPERATIONS[Int(code[at])]
         var values: [Int] = []
         at += 1

         for operand in operation.operands
         {
            let raw = (0..<operand.size).reduce(0) { $0 | Int(code[at + $1]) << ($1 * BYTE_BITS) }
            let span = 1 << (operand.size * BYTE_BITS)
            values.append(operand.is_signed && raw >= span / 2 ? raw - span : raw)
            at += operand.size
         }

         found.append(Instruction(place: place, operation: operation, values: values))
      }

      return found
   }

   /// The most values a program has on its stack, from its code.
   static func deepest_stack(_ code: [UInt8], _ called: [Int: Int]) -> Int
   {
      let instructions = instructions(code)
      let index = Dictionary(uniqueKeysWithValues: instructions.enumerated().map { ($1.place, $0) })
      var depths = [0: 0]
      var open = [0]
      var most = 0

      while let place = open.popLast()
      {
         let number = index[place]!
         let (operation, values) = (instructions[number].operation, instructions[number].values)
         let name = operation.name
         let extra = name == "Pick" ? values[0] : name == "SetTypes" ? values[1] : 0
         let depth = depths[place]!
         let after = depth - operation.pops - extra + operation.pushes
         most = max(most, after, name == "Call" ? depth + (called[values[0]] ?? 0) : 0)

         var next: [Int] = []

         if !EffectOpcodes.TERMINAL.contains(name), name != "Jmp", number + 1 < instructions.count
         {
            next.append(instructions[number + 1].place)
         }

         if let jump = operation.operands.firstIndex(of: .offset)
         {
            next.append(values[jump])
         }

         for place in next where depths[place] == nil
         {
            depths[place] = after
            open.append(place)
         }
      }

      return most
   }

   /// Moves the numbers of a program's locals above those of the programs that call it.
   static func moved(_ code: [UInt8], _ locals: [Int], by base: Int) -> [UInt8]
   {
      var made = code

      for place in locals
      {
         made[place] = UInt8(truncatingIfNeeded: Int(made[place]) + base)
      }

      return made
   }
}
