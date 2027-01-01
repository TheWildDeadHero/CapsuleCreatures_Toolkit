import Foundation

/// A game's manifests as they are edited now: other pages' unsaved documents, then the files. A file that did not
/// change since it was read is not read again.
final class GameManifests
{
   /// The documents with unsaved changes.
   private let changed: () -> [Document]
   private var kept: [String: (time: Date?, data: JsonObject)] = [:]

   init(changed: @escaping () -> [Document])
   {
      self.changed = changed
   }

   /// A manifest, to look at only.
   func read(_ path: String) throws -> JsonObject
   {
      let full_path = Files.full_path(path)
      let real_path = Files.real_path(path)
      return try changed().first { Files.real_path($0.path) == real_path }?.data ?? saved(full_path)
   }

   private func saved(_ path: String) throws -> JsonObject
   {
      let time = Files.changed(path)

      if let found = kept[path], time != nil, found.time == time
      {
         return found.data
      }

      kept[path] = nil
      let data = try JsonText.load(path)
      kept[path] = (time, data)
      return data
   }

   /// What compilers read.
   /// - Parameter own: documents read besides the unsaved ones.
   func sources(_ own: [Document]) -> ManifestSources
   {
      // A manifest may be named through a link, so each one is found by its real path too.
      let documents = (changed() + own).flatMap { document in
         Set([document.path, Files.real_path(document.path)]).map { ($0, Json.object(document.data)) }
      }

      var sources = ManifestSources(Dictionary(documents) { $1 })
      sources.read_file = { [unowned self] in try saved($0) }
      return sources
   }

   /// Another one after each change of an unsaved document or of one of some files.
   func state(_ paths: [String]) -> [String]
   {
      return changed().map { "\($0.path):\($0.revision)" } +
             paths.map { "\(Files.changed($0)?.timeIntervalSinceReferenceDate ?? 0)" }
   }
}
