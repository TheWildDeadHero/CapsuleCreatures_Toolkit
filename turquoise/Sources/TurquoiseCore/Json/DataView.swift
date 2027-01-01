/// A JSON file of any kind, to look at: long lists are split into parts, so a large file opens at once.
struct DataView
{
   /// A value with its name in the one it is in.
   struct Entry
   {
      let name: String
      let value: Json

      /// The part of a long list or object it stands for, or nil for the whole value.
      var part: Range<Int>?

      /// What it holds, in a few words.
      var summary: String
      {
         return part.map { "(\($0.count) of \(DataView.count(value)))" } ?? DataView.summary(value)
      }

      /// Whether it has entries of its own.
      var is_container: Bool { part != nil || DataView.count(value) > 0 }

      /// What is inside it.
      var entries: [Entry]
      {
         let count = DataView.count(value)

         guard part == nil, count > DataView.PART else
         {
            return DataView.items(value, part ?? 0..<count)
         }

         return stride(from: 0, to: count, by: DataView.PART).map { start in
            let end = min(start + DataView.PART, count)
            let name = "\(start)-\(end - 1)"
            return Entry(name: value.array == nil ? name + " (keys)" : "[\(name)]", value: value, part: start..<end)
         }
      }
   }

   /// The most items shown together.
   static let PART = 200

   /// The most characters of a text shown.
   private static let SUMMARY_LENGTH = 80

   /// Schemas a page of the Studio edits.
   private static let EDITED: Set =
      ["capsule.assets/1", "capsule.world/1", "capsule.tileset/2", "capsule.map/2", "capsule.battle/1",
       "capsule.ruleset/2", "capsule.structure/1", "capsule.bench/1", "capsule.testsave/1", "capsule.encounters/1",
       "capsule.project/1", "capsule.codepage/1", "capsule.texts/1", "capsule.font/2", "capsule.audio/1",
       "capsule.field/1", "capsule.bestiary/1"]

   let path: String
   let data: Json
   private let size: Int

   init(_ path: String) throws
   {
      self.path = path

      do
      {
         let content = try Files.read(path)
         size = content.count
         data = try JsonText.parse(String(decoding: content, as: UTF8.self))
      }
      catch
      {
         throw DocumentError("\(Files.name(of: path)): \(words(for: error))")
      }
   }

   var schema: String? { data.object?.text("schema") }

   /// The file as the outermost entry.
   var top: Entry { Entry(name: Files.name(of: path), value: data) }

   /// What the file is, in a line.
   var banner: String
   {
      let what = schema.map { "schema \($0)" } ?? "no schema"
      let is_edited = schema.map(DataView.EDITED.contains) == true
      let owner = is_edited ? "a studio editor opens it for editing"
                            : "no studio editor: importer / game data, shown read-only"
      return "\(Files.name(of: path)) (\(size) bytes, \(what)): read-only here; \(owner)"
   }

   private static func count(_ value: Json) -> Int { value.array?.count ?? value.object?.count ?? 0 }

   private static func items(_ value: Json, _ part: Range<Int>) -> [Entry]
   {
      if let list = value.array
      {
         return part.map { Entry(name: "[\($0)]", value: list.items[$0]) }
      }

      return value.object.map { Array($0.entries)[part] }?.map { Entry(name: $0, value: $1) } ?? []
   }

   /// A value in one line.
   static func summary(_ value: Json) -> String
   {
      if value.object != nil
      {
         return "{\(count(value)) keys}"
      }

      if value.array != nil
      {
         return "[\(count(value)) items]"
      }

      let text = JsonText.format_flat(value)
      return text.count > SUMMARY_LENGTH ? text.prefix(SUMMARY_LENGTH - 1) + "…" : text
   }
}
