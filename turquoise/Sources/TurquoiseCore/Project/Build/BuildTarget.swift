/// A system games are built for.
struct BuildTarget: Equatable
{
   /// How the built game starts.
   enum Run: String
   {
      /// The program starts itself.
      case native

      /// In an emulator of the system.
      case gba, dreamcast
   }

   /// The engine's name of the system.
   let id: String
   let title: String
   let debug_preset: String
   let release_preset: String
   let run: Run

   /// The endings of the file to start, the one preferred first.
   let endings: [String]

   #if os(macOS)
   private static let THIS_COMPUTER = "This PC (macOS)"
   #else
   private static let THIS_COMPUTER = "This PC (Linux)"
   #endif

   /// The systems this computer builds for, its own first.
   static let ALL = [
      BuildTarget(id: "desktop", title: THIS_COMPUTER, debug_preset: "desktop-debug",
                  release_preset: "desktop-release", run: .native, endings: [""]),
      BuildTarget(id: "gba", title: "Game Boy Advance", debug_preset: "gba-debug", release_preset: "gba-release",
                  run: .gba, endings: [".gba"]),

      // Without the disc image maker a build makes the program only, which emulators also start.
      BuildTarget(id: "dreamcast", title: "Dreamcast", debug_preset: "dc-debug", release_preset: "dc-release",
                  run: .dreamcast, endings: [".cdi", ".elf"])]

   static func named(_ id: String) throws -> BuildTarget
   {
      guard let target = ALL.first(where: { $0.id == id }) else
      {
         throw DocumentError("this computer cannot build \(JsonText.repr(id)) (it builds " +
                             "\(ALL.map(\.id).joined(separator: ", ")))")
      }

      return target
   }

   /// The engine's preset of a debug or a release build.
   func preset(is_debug: Bool) -> String { is_debug ? debug_preset : release_preset }

   /// The start of the names of what a build makes.
   static let PROGRAM_START = "capsule_"

   /// The name of the file a build is meant to make.
   func file(of game: String) -> String { BuildTarget.PROGRAM_START + game + endings[0] }

   /// The file to start that a build made in its folder, or below it; nil: there is none.
   func output(_ game: String, in folder: String) -> String?
   {
      for ending in endings
      {
         let name = BuildTarget.PROGRAM_START + game + ending
         let direct = Files.join(folder, name)

         if Files.is_file(direct)
         {
            return direct
         }

         if let first = Files.all_files(in: folder).first(where: { Files.name(of: $0) == name })
         {
            return first
         }
      }

      return nil
   }
}
