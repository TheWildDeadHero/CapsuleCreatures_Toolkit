/// The game's field actions that name an object kind or a map tag of its world.
enum BattleTargets
{
   /// The kind of target that names an entry of a world's list.
   static let KINDS: KeyValuePairs = ["object_kinds": "object", "map_tags": "tag"]

   private static let ACTIONS = "field_actions"
   private static let TARGET = "target"

   /// A renamed entry of a world's list.
   typealias Rename = (kind: String, old: String, new: String)

   /// The manifest that holds the field actions of the game a world belongs to; nil when it has none.
   /// - Parameter open: the battle data a page has open; its own documents are used when it is the game's.
   private static func manifest(of world_path: String, _ open: BattleProject?) -> Document?
   {
      guard let project = ProjectManifest.find(for: world_path), let data = try? JsonText.load(project),
            let path = try? ProjectManifest.files(data, at: project)["battle"], Files.exists(path) else
      {
         return nil
      }

      if let open, Files.real_path(open.battle.path) == Files.real_path(path)
      {
         return open.battle.data.has(ACTIONS) ? open.battle : open.structure
      }

      guard let content = try? Document.open(path, schema: BattleManifest.SCHEMA),
            let named = content.data.text(BattleManifest.STRUCTURE_KEY) else
      {
         return nil
      }

      let structure = Files.join(Files.folder(of: content.path), named)

      guard let structure = try? Document.open(structure, schema: BattleManifest.STRUCTURE_SCHEMA) else
      {
         return nil
      }

      return content.data.has(ACTIONS) ? content : structure
   }

   private static func actions(_ manifest: Document, _ kind: String, _ name: String) -> [JsonObject]
   {
      return manifest.data.objects(ACTIONS).filter { $0.child(TARGET)?.text(kind) == name }
   }

   private static func shown(_ action: JsonObject) -> String { "field action \(action["name"].words)" }

   /// The field actions that name an entry of a world's list.
   static func users(_ world_path: String, _ list: String, _ name: String,
                     in open: BattleProject? = nil) -> [String]
   {
      guard let kind = KINDS.first(where: { $0.key == list })?.value, let manifest = manifest(of: world_path, open) else
      {
         return []
      }

      return actions(manifest, kind, name).map(shown)
   }

   /// The world's lists as its file on disk has them.
   static func saved_names(_ world_path: String) -> [[String]]
   {
      let data = try? JsonText.load(world_path)
      return KINDS.map { data?.array($0.key)?.texts ?? [] }
   }

   /// The renames between two saves. A rename keeps its place in the list, so it is a place whose old name is gone and
   /// whose new name is new; adding and removing change the list's length and match nothing.
   static func renames(from before: [[String]], to after: [[String]]) -> [Rename]
   {
      return zip(KINDS, zip(before, after)).flatMap { list, names -> [Rename] in
         let (old, new) = names

         guard old.count == new.count else
         {
            return []
         }

         return zip(old, new).filter { $0 != $1 && !new.contains($0) && !old.contains($1) }
            .map { (list.value, $0, $1) }
      }
   }

   /// Writes a rename into the battle data's file. Battle data that is open with unsaved changes stays unsaved: its
   /// page saves it.
   /// - Returns: the field actions that followed, with both names.
   static func follow(_ world_path: String, _ rename: Rename,
                      in open: BattleProject? = nil) throws -> [String]
   {
      guard let manifest = manifest(of: world_path, open) else
      {
         return []
      }

      let found = actions(manifest, rename.kind, rename.old)

      guard !found.isEmpty else
      {
         return []
      }

      let was_dirty = manifest.dirty
      try manifest.edit("Follow the world's rename")
      {
         found.forEach { $0.child(TARGET)?[rename.kind] = .string(rename.new) }
      }

      if !was_dirty
      {
         try manifest.save()
      }

      return found.map { "\(shown($0)): \(rename.old) -> \(rename.new)" }
   }
}
