/// A command of an affine animation, as the engine stores it.
struct AffineCommand: Equatable
{
   /// What a command does, by its word in the file.
   enum Kind: String, CaseIterable
   {
      case frame, loop, jump, end

      /// The fields a file gives for it, with their limits; the first is also what stands in the first column.
      var fields: [(key: String, range: ClosedRange<Int>)]
      {
         switch self
         {
            case .frame:
               return [("x_scale", AffineCommand.WORD), ("y_scale", AffineCommand.WORD),
                       ("rotation", AffineCommand.TURN), ("duration", AffineCommand.BYTE)]

            case .loop: return [("count", AffineCommand.BYTE)]
            case .jump: return [("target", AffineCommand.BYTE)]
            case .end: return []
         }
      }

      /// A new command of the kind: every field is 0.
      var fresh: JsonObject { JsonObject([("op", .string(rawValue))] + fields.map { ($0.key, .int(0)) }) }
   }

   private static let WORD = -0x8000...0x7FFF
   private static let TURN = -0x80...0x7F
   static let BYTE = 0...0xFF

   /// A frame's change of the x scale; otherwise the number that says what the command is.
   let a: Int

   /// A frame's change of the y scale, a loop's count or a jump's target.
   let b: Int

   /// A frame's change of the rotation, in 256ths of a turn without a sign.
   let rotation: Int

   /// A frame's duration.
   let duration: Int

   init(_ a: Int, _ b: Int = 0, rotation: Int = 0, duration: Int = 0)
   {
      (self.a, self.b, self.rotation, self.duration) = (a, b, rotation & AffineCommand.BYTE.upperBound, duration)
   }

   /// Reads a command of a file; one the engine can't store is refused.
   init(_ entry: Json, _ numbers: AffineNumbers) throws
   {
      let op = entry.object?["op"] ?? .null

      guard let entry = entry.object, let kind = op.text.flatMap(Kind.init) else
      {
         let known = Kind.allCases.map(\.rawValue).joined(separator: ", ")
         throw DocumentError("unknown command \(JsonText.repr(op)) (one of \(known))")
      }

      let values = try kind.fields.map { try ManifestValues.number(entry.get($0.key, missing: 0), kind.rawValue) }

      for (field, value) in zip(kind.fields, values) where !field.range.contains(value)
      {
         throw DocumentError("\(kind.rawValue) \(field.key) \(value) is outside \(field.range.lowerBound) to " +
                             "\(field.range.upperBound)")
      }

      switch kind
      {
         case .frame:
            guard ![numbers.loop, numbers.jump, numbers.end].contains(values[0]) else
            {
               throw DocumentError("frame x_scale \(HexText.of(values[0], digits: 1)) is a command type value")
            }

            self.init(values[0], values[1], rotation: values[2], duration: values[3])

         case .loop: self.init(numbers.loop, values[0])
         case .jump: self.init(numbers.jump, values[0])
         case .end: self.init(numbers.end)
      }
   }
}
