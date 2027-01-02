/// A command animation scripts know: its name and the letters of its operands.
struct AnimationOperation: Equatable
{
   let name: String
   let signature: String

   /// The letters of operands that aren't plain numbers: a list of arguments and an address.
   static let ARGUMENTS: Character = "v"
   static let ADDRESS: Character = "a"

   /// What a symbol stands for, in the order of their numbers, with the letters of operands that name one.
   static let KINDS = ["template", "task", "sound_task", "callback", "data"]
   static let KIND_LETTERS: [Character] = ["T", "K", "S", "C", "D"]

   /// The most arguments a command passes.
   static let MAX_ARGUMENTS = 8

   /// The first number a game may give a command of its own, and the last.
   static let FIRST_GAME = 0x40
   static let LAST = 0xFF

   /// The engine's own commands, by number.
   static let GENERIC = [
      ("end", ""), ("delay", "b"), ("wait_visual", ""), ("wait_sound", ""), ("jump", "a"), ("call", "a"),
      ("return", ""), ("set_arg", "bs"), ("jump_if_arg_eq", "bsa"), ("create_sprite", "Tbv"), ("create_task", "Kbv"),
      ("create_sound_task", "Sbv"), ("load_gfx", "h"), ("unload_gfx", "h"), ("play_se", "hc"), ("set_blend", "bbbbb"),
      ("blend_off", ""), ("bg_show", "bb"), ("bg_scroll", "bss"), ("nop", ""),
   ].map { AnimationOperation(name: $0, signature: $1) }

   /// A number as code stores it.
   struct Storage
   {
      let bytes: Int
      var is_signed = false

      /// The numbers it can hold.
      var range: ClosedRange<Int>
      {
         let count = 1 << (bytes * UInt8.bitWidth)
         return is_signed ? -count / 2...count / 2 - 1 : 0...count - 1
      }

      static let BYTE = Storage(bytes: 1)
      static let HALF = Storage(bytes: 2)
      static let WORD = Storage(bytes: 4)
      static let SIGNED_BYTE = Storage(bytes: 1, is_signed: true)
      static let SIGNED_HALF = Storage(bytes: 2, is_signed: true)
   }

   /// How an operand is stored, or nil for a list or an unknown letter.
   static func storage(_ letter: Character) -> Storage?
   {
      switch letter
      {
         case "b": return .BYTE
         case "c": return .SIGNED_BYTE
         case "h": return .HALF
         case "s": return .SIGNED_HALF
         case "w", ADDRESS: return .WORD
         default: return KIND_LETTERS.contains(letter) ? .HALF : nil
      }
   }
}
