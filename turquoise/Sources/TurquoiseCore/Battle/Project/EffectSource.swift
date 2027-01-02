import Foundation

/// An effect source (a .ceffect file) as a document: its text is edited, undone and saved like a manifest.
public enum EffectSource
{
   /// The schema of the document around the text; the file itself is plain text.
   public static let SCHEMA = "capsule.effect-source/1"

   /// File name ending of an effect source.
   public static let SUFFIX = ".ceffect"

   private static let TEXT_KEY = "text"

   /// Wraps a source's text.
   public static func document(_ text: String, path: String) throws -> Document
   {
      let data = JsonObject([("schema", .string(SCHEMA)), (TEXT_KEY, .string(text))])
      let document = try Document(data: data, path: path, schema: SCHEMA)
      document.writer = { try Files.write($0.path, Array(EffectSource.text(of: $0).utf8)) }
      return document
   }

   /// Opens a source's file.
   public static func open(_ path: String) throws -> Document
   {
      guard let text = String(validatingUTF8: try Files.read(path).map(CChar.init(bitPattern:)) + [0]) else
      {
         throw DocumentError("\(path): not UTF-8 text")
      }

      // Every line end is read as one character, whichever system wrote it.
      let lines = text.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\r", with: "\n")
      return try document(lines, path: path)
   }

   /// The text of a source.
   public static func text(of source: Document) -> String { source.data.text(TEXT_KEY) ?? "" }

   /// Replaces a source's text as one undo step, or as a part of the step open now.
   static func write(_ source: Document, _ text: String, _ label: String) throws
   {
      guard text != self.text(of: source) else
      {
         return
      }

      try source.edit(label) { source.data[TEXT_KEY] = .string(text) }
   }
}
