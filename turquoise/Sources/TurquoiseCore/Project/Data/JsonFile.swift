/// Any JSON file, read to be shown: data files no page edits, such as those of an imported game.
struct JsonFile
{
   /// The schemas a page of the editor writes.
   private static let EDITED: Set<String> = [
      "capsule.assets/1", "capsule.world/1", "capsule.tileset/2", "capsule.map/2", "capsule.battle/1",
      "capsule.ruleset/2", "capsule.structure/1", "capsule.effect-source/1", "capsule.bench/1", "capsule.testsave/1",
      "capsule.encounters/1", "capsule.project/1", "capsule.codepage/1", "capsule.texts/1", "capsule.font/2",
      "capsule.screen-plan/1", "capsule.audio/1", "capsule.affine-anims/1", "capsule.field/1", "capsule.bestiary/1"]

   private static let SCHEMA = "schema"

   let path: String
   let data: Json

   /// Its size in bytes.
   let size: Int

   init(path: String) throws
   {
      let name = Files.name(of: path)

      do
      {
         let bytes = try Files.read(path)

         guard let text = String(bytes: bytes, encoding: .utf8) else
         {
            throw DocumentError("it is no text in UTF-8")
         }

         size = bytes.count
         data = try JsonText.parse(text)
      }
      catch
      {
         throw DocumentError("\(name): \(words(for: error))")
      }

      self.path = Files.real_path(path)
   }

   /// The schema it names, or nil.
   var schema: String? { data.object?.text(JsonFile.SCHEMA) }

   /// Whether a page of the editor edits such files.
   var is_editable: Bool { schema.map(JsonFile.EDITED.contains) == true }

   /// The line above its tree.
   var banner: String
   {
      let kind = schema.flatMap { $0.isEmpty ? nil : "schema \($0)" } ?? "no schema"
      let owner = is_editable ? "a studio editor opens it for editing"
                  : "no studio editor: importer / game data, shown read-only"
      return "\(Files.name(of: path)) (\(size) bytes, \(kind)): read-only here; \(owner)"
   }
}
