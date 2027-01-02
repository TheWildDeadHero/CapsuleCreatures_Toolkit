/// Finds the emulators built games start in.
struct Emulators
{
   private static let GBA_VARIABLE = "CAPSULE_GBA_EMULATOR"
   private static let DREAMCAST_VARIABLE = "CAPSULE_DC_EMULATOR"
   private static let NOCASH_VARIABLE = "CAPSULE_NOCASH_GBA"

   private static let MGBA_PROGRAMS = ["mgba-qt", "mgba", "mGBA"]
   private static let MGBA_FLATPAK = "io.mgba.mGBA"
   private static let MGBA_APP = "/Applications/mGBA.app/Contents/MacOS/mGBA"

   /// Where mGBA built from its own sources is, in a clone beside the toolkit.
   private static let MGBA_CLONES = ["mgba/build/qt/mgba-qt", "mgba/build/mgba-qt", "mgba/build/qt/mGBA.exe",
                                     "mgba/build/mGBA.exe"]

   private static let NOCASH = "NO$GBA.EXE"
   private static let NOCASH_FOLDERS = ["no$gba", "nocash", "NO$GBA"]
   private static let WINE = "wine"
   private static let WINE_DRIVE = ".wine/drive_c"
   private static let WINDOWS_ENDING = ".exe"

   private static let DREAMCAST_PROGRAMS = ["flycast", "redream", "lxdream"]
   private static let DREAMCAST_FLATPAK = "org.flycast.Flycast"
   private static let FLYCAST_APP = "/Applications/Flycast.app/Contents/MacOS/Flycast"

   private static let FLATPAK = "flatpak"
   private static let FLATPAK_FOLDER = "/var/lib/flatpak/app"
   private static let OWN_FLATPAK_FOLDER = ".local/share/flatpak/app"

   let host: BuildHost

   /// The folder the toolkit's own folder is in.
   let workspace: String

   private func flatpak(_ id: String) -> [String]?
   {
      let folders = [Emulators.FLATPAK_FOLDER, Files.join(host.home, Emulators.OWN_FLATPAK_FOLDER)]
      return host.find(Emulators.FLATPAK) != nil && folders.contains { Files.is_folder(Files.join($0, id)) }
             ? [Emulators.FLATPAK, "run", id] : nil
   }

   private func nocash() -> [String]?
   {
      let drive = Files.join(host.home, Emulators.WINE_DRIVE)
      let places = [host.value(Emulators.NOCASH_VARIABLE), host.find(Emulators.NOCASH)].compactMap { $0 } +
                   [workspace, drive].flatMap { folder in
                      Emulators.NOCASH_FOLDERS.map { Files.join(folder, "\($0)/\(Emulators.NOCASH)") }
                   }

      guard let program = places.first(where: Files.is_file), let wine = host.find(Emulators.WINE) else
      {
         return nil
      }

      return [wine, program]
   }

   private func gba() throws -> [String]?
   {
      if let given = host.value(Emulators.GBA_VARIABLE)
      {
         return try ShellWords.split(given)
      }

      if let found = Emulators.MGBA_PROGRAMS.lazy.compactMap(host.find).first
      {
         return [found]
      }

      let places = [Emulators.MGBA_APP] + Emulators.MGBA_CLONES.map { Files.join(workspace, $0) }
      return flatpak(Emulators.MGBA_FLATPAK) ?? places.first(where: Files.is_file).map { [$0] } ?? nocash()
   }

   private func dreamcast() throws -> [String]?
   {
      if let given = host.value(Emulators.DREAMCAST_VARIABLE)
      {
         return try ShellWords.split(given)
      }

      if let found = Emulators.DREAMCAST_PROGRAMS.lazy.compactMap(host.find).first
      {
         return [found]
      }

      return flatpak(Emulators.DREAMCAST_FLATPAK) ??
             (Files.is_file(Emulators.FLYCAST_APP) ? [Emulators.FLYCAST_APP] : nil)
   }

   /// What starts a system's games, without the game's file; nil: nothing was found.
   func command(for target: BuildTarget) throws -> [String]?
   {
      switch target.run
      {
         case .native:
            return []

         case .gba:
            return try gba()

         case .dreamcast:
            return try dreamcast()
      }
   }

   /// What to install when no emulator was found.
   static func wanted(for target: BuildTarget) -> String
   {
      return target.run == .gba
             ? "no GBA emulator found: install mGBA (or No$GBA), or set \(GBA_VARIABLE) to the emulator's command"
             : "no Dreamcast emulator found: install Flycast, or set \(DREAMCAST_VARIABLE) to the emulator's command"
   }

   /// The command of a program the user chose: Windows programs run in Wine.
   static func command(of program: String) -> [String]
   {
      return program.lowercased().hasSuffix(WINDOWS_ENDING) ? [WINE, program] : [program]
   }
}
