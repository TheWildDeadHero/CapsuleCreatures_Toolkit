import Foundation

/// The sounds a game has, to check those a door names: the engine takes any name.
struct DoorSounds
{
   private static let PREFIX = "sound:"
   private static let CONSTANT = "const"
   private static let BLANKS: Set<Character> = [" ", "\t"]

   /// The names there are.
   let keys: Set<String>

   /// Whether the game's scripts were found, whose constants name sounds too.
   let has_scripts: Bool

   /// Gathers the sounds of a manifest and of its game's scripts.
   init(_ project: AssetProject)
   {
      let assets = project.assets().map { $0["key"].words }.filter { $0.hasPrefix(DoorSounds.PREFIX) }
      let scripts = GameFiles.scripts(for: project.document.path)
      has_scripts = scripts != nil

      let constants = scripts.map { manifest in
         ((try? JsonText.load(manifest))?.array("sources")?.items ?? []).flatMap {
            DoorSounds.constants(Files.join(Files.folder(of: manifest), $0.words))
         }
      } ?? []

      keys = Set(assets + constants.map { DoorSounds.PREFIX + $0 })
   }

   /// The constants a script source declares.
   private static func constants(_ path: String) -> [String]
   {
      guard let bytes = try? Files.read(path), let text = String(validatingUTF8: bytes.map(CChar.init(bitPattern:)) +
                                                                 [0])
      else
      {
         return []
      }

      return text.unicodeScalars.split(separator: "\n").compactMap { constant(Substring($0)) }
   }

   /// The name a line declares as a constant ("const NAME = ..."), or nil.
   private static func constant(_ line: Substring) -> String?
   {
      let declaration = line.drop(while: BLANKS.contains)
      let rest = declaration.dropFirst(CONSTANT.count)

      guard declaration.hasPrefix(CONSTANT), rest.first.map(BLANKS.contains) == true else
      {
         return nil
      }

      let name = rest.drop(while: BLANKS.contains).prefix { $0.isLetter || $0.isNumber || $0 == "_" }
      let after = name.base[name.endIndex...].drop(while: BLANKS.contains)
      let is_name = name.first.map { $0.isASCII && !$0.isNumber } == true
      return is_name && after.first == "=" ? String(name) : nil
   }

   /// What is wrong with the sounds a door names.
   func problems(_ door: JsonObject) -> [String]
   {
      let sounds = door.child(DoorEdits.SOUNDS) ?? JsonObject()

      return sounds.keys.sorted().compactMap { movement in
         let name = sounds[movement]
         let start = "warning: \(door["key"].words) \(movement) sound"

         guard let text = name.text, text.hasPrefix(DoorSounds.PREFIX) else
         {
            return "\(start) \(JsonText.repr(name)) is no sound key (\(DoorSounds.PREFIX)NAME)"
         }

         let places = has_scripts ? "a sound asset or a scripts constant"
                                  : "a sound asset (no scripts manifest found near the manifest)"
         return keys.contains(text) ? nil : "\(start) \(text): the game has no such sound (\(places))"
      }
   }
}
