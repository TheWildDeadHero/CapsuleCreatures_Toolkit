import Foundation

/// The files an audio manifest names: samples, and songs as bytes, as text or as MIDI files.
public enum SoundFiles
{
   private static let SECTIONS = ["samples", "songs"]
   private static let FIELDS = ["data", "asm", "midi"]

   /// The paths the manifest names, in order.
   public static func paths(_ document: Document) -> [String]
   {
      guard document.schema == AudioFormat.SCHEMA else
      {
         return []
      }

      return SECTIONS.flatMap(document.data.objects).flatMap { FIELDS.compactMap($0.text) }
   }

   /// A file's bytes: the unsaved import, or the file beside the manifest.
   public static func read(_ document: Document, _ relative: String) throws -> [UInt8]
   {
      return try document.pending_sounds[relative]
         ?? read(Files.join(Files.folder(of: document.path), relative), shown: relative)
   }

   /// A file's bytes.
   /// - Parameters:
   ///   - path: The file.
   ///   - shown: Its name in a message.
   public static func read(_ path: String, shown: String) throws -> [UInt8]
   {
      guard Files.exists(path) else
      {
         throw DocumentError("\(shown): No such file or directory")
      }

      do
      {
         return try Files.read(path)
      }
      catch
      {
         throw DocumentError("\(shown): \(words(for: error))")
      }
   }

   /// A path for a new file that nothing uses yet: "folder/stem.bin", numbered when needed.
   public static func unique_path(_ document: Document, folder: String, stem: String, suffix: String) -> String
   {
      let used = Set(paths(document)).union(document.pending_sounds.keys)
      let base = Files.folder(of: document.path)
      var number = 0

      while true
      {
         let name = "\(folder)/\(stem)\(number == 0 ? "" : "_\(number)")\(suffix)"

         if !used.contains(name) && !Files.exists(Files.join(base, name))
         {
            return name
         }

         number += 1
      }
   }
}
