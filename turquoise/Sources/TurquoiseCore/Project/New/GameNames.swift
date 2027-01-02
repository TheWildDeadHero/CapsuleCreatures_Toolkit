/// The names the engine's build and the consoles need, made from the name the user gives a game.
enum GameNames
{
   private static let NOT_IN_BUILD_NAME = Pattern("[^A-Za-z0-9_]+")
   private static let BUILD_NAME = "game"
   private static let BEFORE_DIGIT = "game_"

   /// The header of a GBA ROM holds 12 capital letters, digits and spaces.
   private static let NOT_IN_HEADER = Pattern("[^A-Z0-9 ]")
   private static let HEADER_LENGTH = 12
   private static let HEADER = "NEW GAME"

   /// What a text in the first scene's source cannot hold: it is a C++ text, and "@" marks what is filled in.
   private static let NOT_IN_TITLE = Pattern("[^\\x20-\\x7e]|[\"\\\\@]")
   private static let TITLE_LENGTH = 28
   private static let TITLE = "New game"

   private static let SPACES = Pattern(#"\s+"#)

   /// The game's code in the header of a GBA ROM until its maker gives it one, and who made it.
   static let ROM_CODE = "CNEW"
   static let ROM_MAKER = "00"

   private static func one_spaced(_ text: String, length: Int) -> String
   {
      return String(SPACES.replace(in: text) { _ in " " }.trimmed.prefix(length)).trimmed
   }

   /// A name for a program: letters, digits and "_".
   static func build(_ name: String) -> String
   {
      let made = NOT_IN_BUILD_NAME.replace(in: name) { _ in "_" }.split(separator: "_",
                                                                        omittingEmptySubsequences: false)
      let inner = made.drop { $0.isEmpty }.reversed().drop { $0.isEmpty }.reversed().joined(separator: "_")

      guard let first = inner.first else
      {
         return BUILD_NAME
      }

      return first.isNumber ? BEFORE_DIGIT + inner : inner
   }

   /// The title in the header of a GBA ROM.
   static func rom_title(_ name: String) -> String
   {
      let title = one_spaced(NOT_IN_HEADER.replace(in: name.uppercased()) { _ in " " }, length: HEADER_LENGTH)
      return title.isEmpty ? HEADER : title
   }

   /// The game's name as the first scene shows it.
   static func title(_ name: String) -> String
   {
      let title = one_spaced(NOT_IN_TITLE.replace(in: name) { _ in " " }, length: TITLE_LENGTH)
      return title.isEmpty ? TITLE : title
   }
}
