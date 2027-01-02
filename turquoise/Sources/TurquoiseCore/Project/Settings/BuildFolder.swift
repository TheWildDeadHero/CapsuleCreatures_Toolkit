import Foundation

/// A folder CMake builds in, and the settings of its cache file that the engine's GBA link reads.
struct BuildFolder
{
   /// The settings of the GBA link.
   struct LinkSettings
   {
      /// Whether the link fails when a program does not fit.
      let has_checks: Bool

      /// Bytes kept free for the stack.
      let reserve: Int

      /// The size of the screen arena for every game, or nil: each game's own.
      let arena: Int?

      /// Whether the folder builds for the GBA.
      let is_gba: Bool
   }

   private static let FILE = "CMakeCache.txt"

   /// The folder of a game that holds a build folder per preset.
   private static let GAME_BUILDS = "build"

   static let CHECKS = "CAPSULE_GBA_MEMORY_CHECKS"
   static let RESERVE = "CAPSULE_GBA_STACK_RESERVE"
   static let ARENA = "CAPSULE_SCREEN_ARENA_BYTES"
   private static let HEADER_FIXER = "CAPSULE_GBAFIX"
   private static let TOOLCHAIN = "CMAKE_TOOLCHAIN_FILE"
   private static let SYMBOL_LISTER = "CMAKE_NM"

   /// The settings that can be changed here, with their types in the cache.
   private static let TYPES = [(CHECKS, "BOOL"), (RESERVE, "STRING"), (ARENA, "STRING")]
   private static let DEFAULT_RESERVE = 2048
   static let RESERVES = 0...32768
   private static let TRUE_WORDS: Set<String> = ["1", "ON", "YES", "TRUE", "Y"]
   private static let LINE = Pattern(#"^([A-Za-z_][A-Za-z0-9_.-]*):([A-Z]+)=(.*)$"#)

   let path: String

   /// The engine the folder belongs to, for its own reserve, or nil.
   let engine: String?

   private var file: String { Files.join(path, BuildFolder.FILE) }

   init(_ path: String, engine: String?)
   {
      self.path = path
      self.engine = engine
   }

   private func lines() throws -> [String]
   {
      guard Files.is_file(file) else
      {
         throw DocumentError("\(path): no \(BuildFolder.FILE) (configure the build folder with CMake first)")
      }

      return try Files.text(file).python_lines
   }

   /// The entries of the cache: their values by their names.
   func cache() throws -> [String: String]
   {
      var found: [String: String] = [:]

      for line in try lines()
      {
         if let match = BuildFolder.LINE.start(of: line)
         {
            found[match.text(1)] = match.text(3)
         }
      }

      return found
   }

   private static func is_gba(_ cache: [String: String]) -> Bool
   {
      let toolchain = (cache[TOOLCHAIN] ?? "").lowercased()
      return cache[HEADER_FIXER] != nil || Files.name(of: toolchain).contains("gba") || toolchain.contains("devkitarm")
   }

   /// The engine's own reserve.
   private var engine_reserve: Int
   {
      guard let engine, let text = try? Files.text(Files.join(engine, "CMakeLists.txt")),
            let match = Pattern(#"set\("# + BuildFolder.RESERVE + #"\s+(\d+)"#).first(in: text) else
      {
         return BuildFolder.DEFAULT_RESERVE
      }

      return Int(match.text(1)) ?? BuildFolder.DEFAULT_RESERVE
   }

   /// The settings of the link; what the cache lacks is the engine's own.
   func settings() throws -> LinkSettings
   {
      let cache = try cache()
      let checks = (cache[BuildFolder.CHECKS] ?? "ON").uppercased()
      return LinkSettings(has_checks: BuildFolder.TRUE_WORDS.contains(checks),
                          reserve: cache[BuildFolder.RESERVE].flatMap(PythonNumber.parse) ?? engine_reserve,
                          arena: cache[BuildFolder.ARENA].flatMap(PythonNumber.parse),
                          is_gba: BuildFolder.is_gba(cache))
   }

   /// Sets an entry of the cache; the next build reads it.
   func set(_ name: String, _ value: String) throws
   {
      guard let type = BuildFolder.TYPES.first(where: { $0.0 == name })?.1 else
      {
         throw DocumentError("\(name): only \(BuildFolder.TYPES.map(\.0).joined(separator: ", ")) are set here")
      }

      if name == BuildFolder.CHECKS, !["ON", "OFF"].contains(value.uppercased())
      {
         throw DocumentError("\(BuildFolder.CHECKS) is ON or OFF")
      }

      if name == BuildFolder.RESERVE
      {
         guard let bytes = PythonNumber.parse(value) else
         {
            throw DocumentError("\(name): a number of bytes, got \(JsonText.repr(value))")
         }

         guard BuildFolder.RESERVES.contains(bytes) else
         {
            throw DocumentError("\(name): \(BuildFolder.RESERVES.lowerBound)-\(BuildFolder.RESERVES.upperBound) bytes")
         }
      }

      if name == BuildFolder.ARENA, !value.isEmpty
      {
         _ = try BuildSettings.setting(BuildSettings.ARENA)?.parse(.string(value))
      }

      var lines = try lines()

      if let place = lines.firstIndex(where: { BuildFolder.LINE.start(of: $0)?.text(1) == name })
      {
         let kept = BuildFolder.LINE.start(of: lines[place])?.text(2) ?? type
         lines[place] = "\(name):\(kept)=\(value)"
      }
      else
      {
         lines.append("\(name):\(type)=\(value)")
      }

      try Files.write(file, Array((lines.joined(separator: "\n") + "\n").utf8))
   }

   /// The build folders of a game: its folder itself, those in it and those in its "build" folder; the ones that build
   /// for the GBA first.
   static func near(_ start: String, engine: String?) -> [String]
   {
      let candidates = [start] + Files.folders(in: start) + Files.folders(in: Files.join(start, GAME_BUILDS))
      let found = candidates.filter { Files.is_file(Files.join($0, FILE)) }.map { path in
         let cache = try? BuildFolder(path, engine: engine).cache()
         return (path: path, is_gba: cache.map(is_gba) ?? false)
      }

      return found.enumerated().sorted { a, b in
         let (left, right) = (a.element, b.element)

         if left.is_gba != right.is_gba
         {
            return left.is_gba
         }

         let names = (Files.name(of: left.path), Files.name(of: right.path))
         return names.0 == names.1 ? a.offset < b.offset : names.0 < names.1
      }.map(\.element.path)
   }

   /// The program that lists symbols: the folder's own, one for the GBA's processor, else the system's.
   func symbol_lister() -> String?
   {
      if let own = (try? cache())?[BuildFolder.SYMBOL_LISTER], !own.isEmpty, Files.is_file(own)
      {
         return own
      }

      return Programs.find("arm-none-eabi-nm") ?? Programs.find("nm")
   }
}
