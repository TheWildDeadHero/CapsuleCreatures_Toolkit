import Foundation

/// The effect files a battle lists: every owner's code, and the points among it (parts of the engine's
/// tools/battlec/logic.py).
struct LogicSources
{
   /// The list of the owners of each kind.
   static let LOGIC_KINDS: OrderedMap<String, String> = OrderedMap([
      ("move", "moves"), ("passive", "passives"), ("item", "items"), ("status", "statuses"),
      ("weather", "weathers"), ("volatile", "volatiles"), ("side_condition", "side_conditions"),
      ("field_condition", "field_conditions"),
   ])

   /// The kind of the game's own rules, which are in no list.
   static let GLOBAL_KIND = EffectLanguage.GLOBAL_KIND

   /// The hooks a battle runs for the game's own rules.
   static let GLOBAL_HOOKS = ["encounter", "encounter_made", "steps", "combine", "hatch"]

   /// Kinds that no point reads.
   private static let NO_POINT_KINDS: Set = ["field_condition"]

   /// Every owner's code without its points, in the order of the files.
   private(set) var logic: OrderedMap<OwnerKey, JsonObject> = OrderedMap()

   /// The points of each owner's code.
   private(set) var points: [OwnerKey: [JsonObject]] = [:]

   /// Where the code is written.
   private(set) var places = EffectPlaces()

   /// Reads the files.
   /// - Parameters:
   ///   - folder: the folder the paths start at.
   ///   - sources: open files, with their unsaved text.
   init(_ value: Json, folder: String, _ sources: ManifestSources, _ where_: String) throws
   {
      guard !value.is_null else
      {
         return
      }

      guard let paths = value.array, paths.texts.count == paths.count else
      {
         throw ManifestError("\(where_): effects must be a list of .ceffect paths")
      }

      let owners = try paths.texts.flatMap { try load($0, folder: folder, sources, where_) }

      for owner in owners
      {
         try add(owner)
      }
   }

   private mutating func load(_ name: String, folder: String, _ sources: ManifestSources,
                              _ where_: String) throws -> [JsonObject]
   {
      let text = try LogicSources.text(name, folder: folder, sources, where_)
      let parsed: (tree: JsonObject, places: EffectPlaces)

      do
      {
         parsed = try EffectParser.parse(text, name)
      }
      catch let error as ScriptError
      {
         throw ManifestError("\(where_): \(error.message)")
      }

      places.merge(parsed.places)
      places.keep(parsed.tree)
      let owners = parsed.tree.objects("owners").filter { $0.has("owner") }

      for owner in owners
      {
         owner.objects("handlers").forEach { places.set($0, file: name) }
         try check_kind(owner, name)
      }

      return owners
   }

   private static func text(_ name: String, folder: String, _ sources: ManifestSources,
                            _ where_: String) throws -> String
   {
      let path = Files.full_path(Files.join(folder, name))

      if let open = sources.documents[path]
      {
         guard let text = open.text else
         {
            throw ManifestError("\(where_): the unsaved source of \(name) must be its text")
         }

         return text
      }

      guard is_file(path) else
      {
         throw ManifestError("\(where_): effects lists \(name), which does not exist")
      }

      do
      {
         return String(decoding: try Files.read(path), as: UTF8.self)
      }
      catch
      {
         throw ManifestError("\(where_): cannot read \(name) (\(words(for: error)))")
      }
   }

   private static func is_file(_ path: String) -> Bool
   {
      var is_folder: ObjCBool = false
      return FileManager.default.fileExists(atPath: path, isDirectory: &is_folder) && !is_folder.boolValue
   }

   private func check_kind(_ owner: JsonObject, _ file: String) throws
   {
      let key = LogicSources.key(of: owner)
      let is_global = key.kind == LogicSources.GLOBAL_KIND
      let kinds = LogicSources.LOGIC_KINDS.keys

      guard is_global || kinds.contains(key.kind) else
      {
         throw ManifestError("\(file): \(key.kind) \(JsonText.repr(key.name)): a battle's .ceffect holds " +
                             "\(BattleChecks.listed(kinds + [LogicSources.GLOBAL_KIND])) owners")
      }

      let known = owner.objects("handlers").allSatisfy { handler in
         handler.text("on").map(LogicSources.GLOBAL_HOOKS.contains) ?? false
      }

      guard !is_global || known else
      {
         throw ManifestError("\(file): global \(JsonText.repr(key.name)): a battle runs a global owner's " +
                             "\(BattleChecks.listed(LogicSources.GLOBAL_HOOKS)) handlers only (no other hook, point " +
                             "or sub)")
      }
   }

   private static func key(of owner: JsonObject) -> OwnerKey
   {
      let own = owner.child("owner")
      return OwnerKey(own?.text("kind") ?? "", own?.text("name") ?? "")
   }

   /// Files an owner under its name, its points apart.
   private mutating func add(_ owner: JsonObject) throws
   {
      let key = LogicSources.key(of: owner)
      let name = JsonText.repr(key.name)

      guard !logic.contains(key) else
      {
         throw ManifestError("\(key.kind) \(name) has logic twice")
      }

      let members = owner.objects("handlers")
      let own = members.filter { $0.has("point") }

      guard own.isEmpty || !LogicSources.NO_POINT_KINDS.contains(key.kind) else
      {
         let words = key.kind.replacing("_", with: " ")
         throw ManifestError("\(key.kind) \(name): \(words)s have no point source (point handlers belong to " +
                             "passives, items, statuses, weathers, moves, volatiles and side conditions)")
      }

      let rest = owner.shallow_copy()
      rest["handlers"] = EffectParser.objects(members.filter { !$0.has("point") })
      logic[key] = rest
      points[key] = own
   }

   /// The code of each owner, by name.
   var by_owner: [OwnerKey: JsonObject] { Dictionary(uniqueKeysWithValues: Array(logic.entries)) }
}
