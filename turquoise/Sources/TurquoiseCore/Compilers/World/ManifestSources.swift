import Foundation

/// Where compilers read manifests from: an editor's open documents first, then the files.
public struct ManifestSources
{
   /// Open documents by full path.
   public var documents: [String: Json]

   /// Reads a file that is not open. An editor may keep what it read.
   var read_file: (String) throws -> JsonObject = { try JsonText.load($0) }

   public init(_ documents: [String: Json] = [:])
   {
      self.documents = documents
   }

   /// A manifest without editor-only data.
   /// - Parameter where_: what an error calls the file.
   public func load(_ path: String, _ where_: String) throws -> Json
   {
      let full_path = Files.full_path(path)

      if let document = documents[full_path]
      {
         return Manifests.strip(document)
      }

      do
      {
         return Manifests.strip(.object(try read_file(full_path)))
      }
      catch let error as JsonError
      {
         throw ManifestError("\(where_): \(error.message)")
      }
      catch
      {
         let reason = Files.exists(full_path) ? words(for: error) : "No such file or directory"
         throw ManifestError("\(where_): cannot read \(full_path): \(reason)")
      }
   }
}
