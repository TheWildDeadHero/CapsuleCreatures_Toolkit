/// The parts of the GBA's wait state register: how long the processor waits for the game pak.
enum WaitStates
{
   /// One part: some bits that pick one of its choices.
   struct Part
   {
      let name: String

      /// Its name for the user.
      let label: String
      let shift: Int

      /// What its bits mean, from 0. Numbers are cycles.
      let choices: [Json]

      /// The choices for the user.
      var labels: [String] { choices.map(Part.label) }

      private static func label(_ choice: Json) -> String
      {
         return choice.integer.map { "\($0) cycle\($0 == 1 ? "" : "s")" } ?? choice.words
      }

      /// The position of its choice in a register value.
      func position(in value: Int) -> Int { value >> shift & (choices.count - 1) }
   }

   private static let FIRST: [Json] = [4, 3, 2, 8]

   static let PARTS = [
      Part(name: "sram", label: "SRAM wait states", shift: 0, choices: FIRST),
      Part(name: "ws0_first", label: "ROM (WS0) first access", shift: 2, choices: FIRST),
      Part(name: "ws0_second", label: "ROM (WS0) sequential access", shift: 4, choices: [2, 1]),
      Part(name: "ws1_first", label: "WS1 first access", shift: 5, choices: FIRST),
      Part(name: "ws1_second", label: "WS1 sequential access", shift: 7, choices: [4, 1]),
      Part(name: "ws2_first", label: "WS2 first access", shift: 8, choices: FIRST),
      Part(name: "ws2_second", label: "WS2 sequential access", shift: 10, choices: [8, 1]),
      Part(name: "phi", label: "PHI terminal output", shift: 11, choices: ["off", "4.19 MHz", "8.38 MHz", "16.78 MHz"]),
      Part(name: "prefetch", label: "Prefetch buffer", shift: 14, choices: ["off", "on"])]

   /// The choice of a part in a register value.
   static func choice(_ name: String, in value: Int) -> Json
   {
      return PARTS.first { $0.name == name }.map { $0.choices[$0.position(in: value)] } ?? .null
   }

   /// A register value with some parts changed.
   static func change(_ value: Int, _ changes: [(String, Json)]) throws -> Int
   {
      var changed = 0
      var choices = PARTS.map { ($0.name, $0.choices[$0.position(in: value)]) }

      for (name, choice) in changes
      {
         if let place = choices.firstIndex(where: { $0.0 == name })
         {
            choices[place].1 = choice
         }
         else
         {
            choices.append((name, choice))
         }
      }

      for (name, choice) in choices
      {
         guard let part = PARTS.first(where: { $0.name == name }) else
         {
            throw DocumentError("unknown WAITCNT field \(JsonText.repr(name))")
         }

         guard let position = part.choices.firstIndex(of: choice) else
         {
            throw DocumentError("WAITCNT \(name): \(JsonText.repr(choice)) is not one of " +
                                JsonText.repr(.array(JsonArray(part.choices))))
         }

         changed |= position << part.shift
      }

      return changed
   }
}
