/// Battle data a new game starts from: a folder with a template.json that names the files of each of its parts.
struct GameTemplate
{
   /// Where a template was found.
   enum Origin: String
   {
      case built_in = "built in"
      case engine = "engine sample"
      case reference = "reference repo"
      case plugin
   }

   static let FILE = "template.json"
   private static let SCHEMA = "capsule.template/1"
   private static let KEYS = ["schema", "id", "name", "description", "version", "editor", "parts"]
   private static let ID = Pattern("^[a-z][a-z0-9_-]*$")

   /// The parts a template may give, in the order they are copied.
   static let PARTS = ["structure", "logic", "content"]

   /// A manifest's notes of the studio, and the template it came from in them.
   static let EDITOR = "editor"
   static let RECORD = "template"
   private static let JSON_ENDING = ".json"

   let id: String
   let name: String
   let description: String
   let version: Int
   let folder: String
   let origin: Origin

   /// The files of each part, relative to the folder.
   let parts: OrderedMap<String, [String]>

   /// The plugin that gave it, or nil.
   let plugin: String?

   /// The template as lists show it.
   var label: String
   {
      let place = [origin.rawValue, plugin].compactMap { $0 }.joined(separator: " ")
      return "\(name) (\(place), version \(version))"
   }

   var files: [String] { parts.values.flatMap { $0 } }

   /// The files of some parts.
   func files(_ wanted: [String]) throws -> [String]
   {
      let unknown = wanted.filter { !parts.contains($0) }

      guard unknown.isEmpty else
      {
         throw DocumentError("template \(id) has no part \(unknown.joined(separator: ", ")) " +
                             "(parts: \(parts.keys.joined(separator: ", ")))")
      }

      return parts.entries.filter { wanted.contains($0.0) }.flatMap { $0.1 }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Reads a template. Throws when a file it names is not there.
   init(path: String, _ origin: Origin, plugin: String? = nil) throws
   {
      let checks = try ManifestChecks.read(path, GameTemplate.FILE, schema: GameTemplate.SCHEMA, kind: "template")
      let (data, place) = (checks.data, checks.place)
      try checks.check_keys(GameTemplate.KEYS)

      guard let id = data.text("id"), GameTemplate.ID.whole(id) != nil else
      {
         throw DocumentError("\(place): id is a lower-case word (letters, digits, - and _), " +
                             "got \(JsonText.repr(data["id"]))")
      }

      self.id = id
      name = try checks.name()

      guard let description = data.has("description") ? data.text("description") : "" else
      {
         throw DocumentError("\(place): description is a text")
      }

      self.description = description
      version = try checks.version()
      parts = try GameTemplate.parts(checks)
      folder = Files.real_path(checks.folder)
      self.origin = origin
      self.plugin = plugin
   }

   private static func parts(_ checks: ManifestChecks) throws -> OrderedMap<String, [String]>
   {
      let known = PARTS.joined(separator: ", ")

      guard let given = checks.data.child("parts"), given.count > 0 else
      {
         throw DocumentError("\(checks.place): parts maps \(known) to lists of files")
      }

      let unknown = given.keys.filter { !PARTS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("\(checks.place): unknown part(s) \(unknown.joined(separator: ", ")) (parts: \(known))")
      }

      var seen: Set<String> = []
      var parts = OrderedMap<String, [String]>([])

      for part in PARTS where given.has(part)
      {
         guard let files = given[part].array, files.count > 0 else
         {
            throw DocumentError("\(checks.place): parts.\(part) lists at least one file")
         }

         parts[part] = try files.items.map { file in
            let relative = try relative(file, "\(checks.place): parts.\(part)")

            guard seen.insert(relative).inserted else
            {
               throw DocumentError("\(checks.place): \(relative) is listed twice")
            }

            guard Files.is_file(Files.join(checks.folder, relative)) else
            {
               throw DocumentError("\(checks.place): parts.\(part) names \(relative), which is not in \(checks.folder)")
            }

            return relative
         }
      }

      return parts
   }

   private static func relative(_ value: Json, _ place: String) throws -> String
   {
      guard let path = value.text, !path.isEmpty, !path.contains("\\") else
      {
         throw DocumentError("\(place): a file is a relative path written with \"/\" (got \(JsonText.repr(value)))")
      }

      guard PlainPath.is_plain(path) else
      {
         throw DocumentError("\(place): \(JsonText.repr(path)) must be a " +
                             "plain relative path inside the template folder")
      }

      return path
   }

   // -- applying -----------------------------------------------------------------------------------------------------

   /// What a manifest keeps of the template it came from.
   var record: Json { ["id": .string(id), "version": .int(version)] }

   /// Copies the files of some parts into a folder. Nothing is copied when a file is there already.
   /// - Parameter wanted: the parts; nil: all of them.
   /// - Returns: the files written.
   @discardableResult
   func apply(to target: String, _ wanted: [String]? = nil) throws -> [String]
   {
      let files = try wanted.map(files) ?? files
      let taken = files.map { Files.join(target, $0) }.filter(Files.exists)

      guard taken.isEmpty else
      {
         throw DocumentError("applying \(id) would overwrite \(taken.joined(separator: ", "))")
      }

      return try files.map { file in
         let copy = Files.join(target, file)
         try Files.write(copy, Files.read(Files.join(folder, file)))
         try note(in: copy)
         return copy
      }
   }

   /// Writes into a copied manifest which template it came from, so a newer version can be compared with it later.
   private func note(in path: String) throws
   {
      guard path.hasSuffix(GameTemplate.JSON_ENDING), let data = try JsonText.parse(Files.text(path)).object,
            data.has("schema") else
      {
         return
      }

      let editor = data.child(GameTemplate.EDITOR) ?? JsonObject()
      editor[GameTemplate.RECORD] = record
      data[GameTemplate.EDITOR] = .object(editor)
      try JsonText.save(path, .object(data))
   }
}
