/// Checks the manifests of templates and samples have in common.
struct ManifestChecks
{
   /// The lowest version of a template or a sample.
   private static let FIRST_VERSION = 1

   let data: JsonObject

   /// The file, for messages.
   let place: String

   /// Reads a manifest. A folder stands for the file in it.
   static func read(_ path: String, _ file: String, schema: String, kind: String) throws -> ManifestChecks
   {
      let manifest = Files.is_folder(path) ? Files.join(path, file) : path
      let data: Json

      do
      {
         data = try JsonText.parse(Files.text(manifest))
      }
      catch
      {
         throw DocumentError("cannot read \(manifest): \(words(for: error))")
      }

      guard let object = data.object, object.text("schema") == schema else
      {
         throw DocumentError("\(manifest): not a \(kind) (schema \(schema))")
      }

      return ManifestChecks(data: object, place: manifest)
   }

   /// The folder the manifest is in.
   var folder: String { Files.folder(of: place) }

   func check_keys(_ known: [String]) throws
   {
      let unknown = data.keys.filter { !known.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("\(place): unknown key(s) \(unknown.joined(separator: ", ")) " +
                             "(keys: \(known.joined(separator: ", ")))")
      }
   }

   func name() throws -> String
   {
      guard let name = data.text("name")?.trimmed, !name.isEmpty else
      {
         throw DocumentError("\(place): name is a text")
      }

      return name
   }

   func version() throws -> Int
   {
      let version = data["version"]

      guard let number = version.integer, number >= ManifestChecks.FIRST_VERSION else
      {
         throw DocumentError("\(place): version is a whole number from \(ManifestChecks.FIRST_VERSION), " +
                             "got \(JsonText.repr(version))")
      }

      return number
   }
}
