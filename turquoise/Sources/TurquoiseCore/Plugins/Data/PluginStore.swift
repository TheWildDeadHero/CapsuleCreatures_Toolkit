import Foundation

/// The documents of a game's files as the pages have them open: plugins' data is changed in those, so saving a page
/// never undoes it.
protocol PluginStore: AnyObject
{
   /// The open document of a file, or nil.
   func find(_ path: String) -> Document?

   /// The document of a file, opened if it is not.
   func document(_ path: String) throws -> Document

   /// The documents with unsaved changes.
   var changed: [Document] { get }

   /// A file as it is edited now, to look at.
   func read(_ path: String) throws -> JsonObject
}

/// JSON files as they are saved. One that did not change since it was read is not read again.
final class ReadFiles
{
   private var known: [String: (time: Date?, data: JsonObject)] = [:]

   func read(_ path: String) throws -> JsonObject
   {
      let time = Files.changed(path)

      if let found = known[path], time != nil, found.time == time
      {
         return found.data
      }

      guard Files.is_file(path), let bytes = try? Files.read(path) else
      {
         let reason = Files.exists(path) ? "it is no file" : "No such file or directory"
         throw DocumentError("\(path): cannot read (\(reason))")
      }

      do
      {
         let data = try JsonText.parse(String(decoding: bytes, as: UTF8.self)).object ?? JsonObject()
         known[path] = (time, data)
         return data
      }
      catch
      {
         throw DocumentError("\(path): invalid JSON (\(words(for: error)))")
      }
   }
}

/// Documents opened from files, for work without a window.
final class PluginFiles: PluginStore
{
   /// The kinds of files the editor changes.
   private static let SCHEMAS = [
      "capsule.assets/1", "capsule.world/1", "capsule.tileset/2", "capsule.map/2", "capsule.battle/1",
      "capsule.ruleset/2", "capsule.structure/1", "capsule.effect-source/1", "capsule.bench/1", "capsule.testsave/1",
      "capsule.encounters/1", "capsule.project/1", "capsule.codepage/1", "capsule.texts/1", "capsule.font/2",
      "capsule.screen-plan/1", "capsule.audio/1", "capsule.affine-anims/1", "capsule.field/1", "capsule.bestiary/1"]

   private var documents = OrderedMap<String, Document>()
   private let files = ReadFiles()

   func read(_ path: String) throws -> JsonObject { try find(path)?.data ?? files.read(path) }

   func find(_ path: String) -> Document? { documents[Files.real_path(path)] }

   func document(_ path: String) throws -> Document
   {
      let place = Files.real_path(path)

      if let open = documents[place]
      {
         return open
      }

      let opened = try Document.open(place, schema: PluginFiles.schema(of: place))
      documents[place] = opened
      return opened
   }

   var changed: [Document] { documents.values.filter(\.dirty) }

   /// The schema of a file the editor can change.
   static func schema(of path: String) throws -> String
   {
      let data: Json

      do
      {
         data = try JsonText.parse(Files.text(path))
      }
      catch
      {
         throw DocumentError("\(path): cannot read (\(words(for: error)))")
      }

      let schema = data.object?["schema"] ?? .null

      guard let name = schema.text, SCHEMAS.contains(name) else
      {
         throw DocumentError("\(path): the Studio does not edit \(JsonText.repr(schema)) files")
      }

      return name
   }
}
