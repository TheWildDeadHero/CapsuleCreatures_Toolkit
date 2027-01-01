import Foundation

/// A game's exclusion manifest: what of the engine it leaves out of its build.
struct Exclusion
{
   static let SCHEMA = "capsule.exclude/1"
   static let MODULES = "modules"
   static let SCRIPT_OPS = "script_ops"

   /// The key of the project manifest that names the file, and the file made when it names none.
   static let KEY = "exclude"
   static let DEFAULT_FILE = "reference/exclude.json"

   /// The reason of a choice the build did not suggest.
   private static let OWN_REASON = "chosen in the studio"
   private static let ITEM_KEYS: Set<String> = ["name", "reason"]
   private static let OTHER_KEYS = ["schema", "game", "generated_from", "about"]
   private static let SCRIPT_MACHINE = "src/script/script_vm.json"
   private static let GENERIC = "generic"

   /// The modules a game can leave out.
   static let MODULE_NAMES = ["combine", "growth", "monster", "seq", "storage"]

   /// A list of parts of the effect machine: its key, what one is called, where its uses are counted, and the
   /// enumeration of the engine's header that holds the parts.
   struct EffectList
   {
      let key: String
      let word: String
      let category: String
      let enumeration: String
   }

   private static let OPERATIONS = EffectList(key: "effect_ops", word: "op", category: "effect.op", enumeration: "Op")
   static let EFFECT_LISTS = [
      OPERATIONS, EffectList(key: "effect_refs", word: "read", category: "effect.ref", enumeration: "Ref"),
      EffectList(key: "effect_hooks", word: "hook", category: "effect.hook", enumeration: "Hook")]

   private static let EFFECT_HEADER = "include/capsule/battle/effect.h"

   /// The operations nearly every effect program needs: only a game without effect logic leaves them out.
   private static let CORE_OPERATIONS: Set = ["End", "Push8", "Push16", "Load", "Store", "Jmp", "Jz", "Get"]

   static let LISTS = [MODULES, SCRIPT_OPS] + EFFECT_LISTS.map(\.key)

   let data: JsonObject

   /// - Parameter place: the file, for messages; empty: a manifest that is not in one yet.
   init(_ data: Json, _ place: String = "") throws
   {
      let start = place.isEmpty ? "" : "\(place): "

      guard let object = data.object, object.text("schema") == Exclusion.SCHEMA else
      {
         throw DocumentError("\(start)schema must be \(Exclusion.SCHEMA)")
      }

      let unknown = object.keys.filter { !(Exclusion.OTHER_KEYS + Exclusion.LISTS).contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("\(start)unknown key(s) \(unknown.joined(separator: ", "))")
      }

      for key in Exclusion.LISTS
      {
         guard let list = object.get(key, missing: []).array else
         {
            throw DocumentError("\(start)\(key) must be a list")
         }

         guard list.items.allSatisfy({ item in
            item.object.map { $0.text("name") != nil && Set($0.keys).isSubset(of: Exclusion.ITEM_KEYS) } ?? false
         }) else
         {
            throw DocumentError("\(start)\(key): each item is {\"name\": ..., \"reason\": ...}")
         }
      }

      self.data = object
   }

   static func load(_ path: String) throws -> Exclusion
   {
      return try Exclusion(.object(JsonText.load(path)), path)
   }

   /// The names a list holds.
   func names(_ key: String) -> [String] { data.objects(key).compactMap { $0.text("name") } }

   private func reasons(_ key: String) -> [String: String]
   {
      return Dictionary(data.objects(key).map { ($0.text("name") ?? "",
                                                 $0["reason"].is_null ? "" : $0["reason"].words) }) { $1 }
   }

   /// A manifest of the chosen names by their lists, each with its reason: the build's, the old manifest's, or that it
   /// was chosen here.
   static func make(_ usage: BuildUsage, _ chosen: [String: [String]], old: Exclusion?) throws -> Exclusion
   {
      let source = usage.suggestion?.data.get("generated_from", missing: .string("usage/\(usage.game).json"))
      let made = JsonObject([("schema", .string(SCHEMA)), ("game", .string(usage.game)),
                             ("generated_from", source ?? .string("usage/\(usage.game).json"))])

      for key in LISTS
      {
         let known = (old?.reasons(key) ?? [:]).merging(usage.suggestion?.reasons(key) ?? [:]) { $1 }
         var seen: Set<String> = []
         let names = (chosen[key] ?? []).filter { seen.insert($0).inserted }
         made[key] = .array(JsonArray(names.map { name in
            let reason = known[name] ?? ""
            return ["name": .string(name), "reason": .string(reason.isEmpty ? OWN_REASON : reason)]
         }))
      }

      return try Exclusion(.object(made))
   }

   /// The operations of the engine's script machine that games may leave out, by their numbers.
   static func script_ops(_ engine: String) throws -> [String]
   {
      let machine = try JsonText.load(Files.join(engine, SCRIPT_MACHINE))
      let ops = machine.objects("ops").filter { $0.text("kind") == GENERIC }
      return ops.sorted { ($0.integer("id") ?? 0) < ($1.integer("id") ?? 0) }.compactMap { $0.text("name") }
   }

   /// The parts of the effect machine a game can leave out, by their lists: all that the engine's header names, in its
   /// order. The effect compiler writes reads and hooks in small letters.
   static func effect_parts(_ engine: String) -> [(list: EffectList, name: String)]
   {
      guard let header = try? Files.text(Files.join(engine, EFFECT_HEADER)) else
      {
         return []
      }

      let lines = header.python_lines.map { String($0) }
      return EFFECT_LISTS.flatMap { list in
         entries(of: list.enumeration, in: lines).map { (list, list.key == OPERATIONS.key ? $0 : in_small_letters($0)) }
      }
   }

   static func is_core(_ list: String, _ name: String) -> Bool
   {
      return list == OPERATIONS.key && CORE_OPERATIONS.contains(name)
   }

   /// The entries of an enumeration of a header: each on a line of its own, with a comma; its count has other letters.
   private static func entries(of enumeration: String, in lines: [String]) -> [String]
   {
      guard let start = lines.firstIndex(of: "enum class \(enumeration) : uint8_t") else
      {
         return []
      }

      let entry = Pattern("^   ([A-Z][A-Za-z0-9]*),")
      return lines[start...].prefix { $0 != "};" }.compactMap { entry.start(of: $0)?[1] }
   }

   /// A name like MapKind as map_kind.
   private static func in_small_letters(_ name: String) -> String
   {
      return name.enumerated().map { $0 > 0 && $1.isUppercase ? "_\($1)" : String($1) }.joined().lowercased()
   }

   // -- the project's manifest ---------------------------------------------------------------------------------------

   /// The file the project names, or nil.
   static func path(_ project: Document) throws -> String?
   {
      if project.data[KEY].is_null
      {
         return nil
      }

      guard let relative = project.data.text(KEY), !relative.isEmpty else
      {
         throw DocumentError("\(JsonText.repr(KEY)) must be a path relative to the game folder")
      }

      return Files.join(ProjectManifest.game_folder(project.path), relative)
   }

   /// The project's manifest, or nil while it has none.
   static func read(_ project: Document) throws -> Exclusion?
   {
      guard let path = try path(project), Files.is_file(path) else
      {
         return nil
      }

      return try load(path)
   }

   /// Writes the manifest. A project that names none gets one, as an undo step of its own.
   /// - Returns: the file, and whether the project names it only now.
   func save(_ project: Document) throws -> (path: String, is_added: Bool)
   {
      let named = try Exclusion.path(project)
      let path = named ?? Files.join(ProjectManifest.game_folder(project.path), Exclusion.DEFAULT_FILE)

      do
      {
         try Files.write(path, Array(JsonLayout.python(indent: 1, is_ascii: false).file(.object(data)).utf8))
      }
      catch
      {
         throw DocumentError("cannot write \(path): \(words(for: error))")
      }

      if named == nil
      {
         try project.edit("Name the exclusion manifest")
         {
            project.data[Exclusion.KEY] = .string(Exclusion.DEFAULT_FILE)
         }
      }

      return (path, named == nil)
   }
}
