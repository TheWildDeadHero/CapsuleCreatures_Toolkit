/// A game of the engine's that can be copied: a program with a sample.json beside its files.
struct SampleGame
{
   /// A folder the engine's programs share, and where a copy keeps it.
   struct Shared
   {
      let template: GameTemplate
      let place: String
   }

   static let FILE = "sample.json"
   private static let SCHEMA = "capsule.sample/1"
   private static let KEYS = ["schema", "id", "name", "description", "version", "shared", "editor"]
   private static let SHARED_KEYS = ["from", "to"]
   private static let ID = Pattern("^[a-z][a-z0-9_]*$")

   /// Folders that hold what is made from the files.
   static let SKIPPED = ["build", "__pycache__", ".git"]

   let id: String
   let name: String
   let description: String
   let version: Int
   let folder: String
   let shared: [Shared]

   var label: String { "\(name) (\(id), version \(version))" }

   // -- reading ------------------------------------------------------------------------------------------------------

   init(path: String) throws
   {
      let checks = try ManifestChecks.read(path, SampleGame.FILE, schema: SampleGame.SCHEMA, kind: "sample")
      let (data, place) = (checks.data, checks.place)
      try checks.check_keys(SampleGame.KEYS)
      folder = Files.real_path(checks.folder)
      let folder_name = Files.name(of: folder)

      guard let id = data.text("id"), SampleGame.ID.whole(id) != nil, id == folder_name else
      {
         throw DocumentError("\(place): id is the app folder's name (\(folder_name)), got \(JsonText.repr(data["id"]))")
      }

      self.id = id
      name = try checks.name()

      guard let description = data.has("description") ? data.text("description") : "",
            !description.contains("\n") else
      {
         throw DocumentError("\(place): description is one line of text")
      }

      self.description = description.trimmed
      version = try checks.version()

      guard Files.is_file(Files.join(folder, NewGame.PROJECT)) else
      {
         throw DocumentError("\(place): the sample's folder has no \(NewGame.PROJECT)")
      }

      guard let given = data.has("shared") ? data["shared"].array : JsonArray([]) else
      {
         throw DocumentError("\(place): shared is a list of {\"from\", \"to\"} entries")
      }

      let own = folder
      shared = try given.items.enumerated().map {
         try SampleGame.shared($1, in: own, "\(place): shared[\($0)]")
      }
   }

   private static func shared(_ entry: Json, in folder: String, _ place: String) throws -> Shared
   {
      guard let entry = entry.object, entry.keys.sorted() == SHARED_KEYS else
      {
         throw DocumentError("\(place): a shared entry is {\"from\": FOLDER, \"to\": FOLDER}")
      }

      guard let from = GamePaths.relative(entry["from"]) else
      {
         throw DocumentError("\(place): from is a relative folder written with \"/\" " +
                             "(got \(JsonText.repr(entry["from"])))")
      }

      guard let to = GamePaths.relative(entry["to"]), PlainPath.is_plain(to) else
      {
         throw DocumentError("\(place): to is a plain relative folder inside the copy " +
                             "(got \(JsonText.repr(entry["to"])))")
      }

      guard !Files.exists(Files.join(folder, to)) else
      {
         throw DocumentError("\(place): to \(JsonText.repr(to)) is taken by the sample's own files")
      }

      return Shared(template: try GameTemplate(path: Files.real_path(Files.join(folder, from)), .engine), place: to)
   }

   // -- copying ------------------------------------------------------------------------------------------------------

   /// The files of a folder, relative to it, without those made from others.
   static func files(in folder: String) -> [String]
   {
      return Files.all_files(in: folder).map { Files.relative($0, to: folder) }.filter { file in
         !file.split(separator: "/").contains { SKIPPED.contains(String($0)) }
      }
   }

   /// The folder a copy goes into: a new or empty one that is not the engine's or the toolkit's.
   static func destination(_ folder: String, _ sources: GameSources) throws -> String
   {
      let place = Files.real_path(folder)

      if let guarded = sources.protected_folders.first(where: { PlainPath.is_inside(place, $0) })
      {
         throw DocumentError("\(place) is inside \(guarded), the engine's or the Studio's own files: copy the sample " +
                             "into a folder of your own (for example in your home folder)")
      }

      guard NewGame.is_free(place) else
      {
         throw DocumentError("\(place) is not an empty folder: a sample is copied into a new folder")
      }

      return place
   }

   /// Copies the sample into a new folder as a game of the user's own: with the files it shares with the engine, and
   /// with names of its own.
   /// - Parameter name: the game's name; nil: the folder's.
   /// - Returns: its project manifest.
   func copy(to picked: String, name: String?, _ sources: GameSources) throws -> String
   {
      let game = try SampleGame.destination(picked, sources)
      let files = SampleGame.files(in: folder).filter { $0 != SampleGame.FILE }

      for file in files
      {
         try Files.write(Files.join(game, file), Files.read(Files.join(folder, file)))
      }

      var moved: [String: String] = [:]

      for share in shared
      {
         let copies = try share.template.apply(to: Files.join(game, share.place))

         for (file, copy) in zip(share.template.files, copies)
         {
            moved[Files.real_path(Files.join(share.template.folder, file))] = copy
         }
      }

      for file in files where file.hasSuffix(GamePaths.JSON_ENDING)
      {
         try GamePaths.follow(moved, in: file, of: game, from: folder)
      }

      let project = Files.join(game, NewGame.PROJECT)
      try rename(project, name.flatMap { $0.isEmpty ? nil : $0 } ?? Files.name(of: game))
      try open_effect_parts(project, in: game)
      let problems = GamePaths.leaving(game)

      guard problems.isEmpty else
      {
         throw DocumentError("the copy of \(id) in \(game) still leads out of its folder: " +
                             problems.joined(separator: "; "))
      }

      return project
   }

   /// Empties the lists of effect parts in a copy's exclusion manifest. The sample uses few of them, but the copy grows
   /// logic of its own, and a part left out would stop its next build.
   private func open_effect_parts(_ project: String, in game: String) throws
   {
      guard let named = try JsonText.load(project).text(Exclusion.KEY), !named.isEmpty else
      {
         return
      }

      let path = Files.join(game, named)

      guard Files.is_file(path) else
      {
         return
      }

      let data = try JsonText.load(path)
      let filled = Exclusion.EFFECT_LISTS.map(\.key).filter { data[$0].is_truthy }

      guard !filled.isEmpty else
      {
         return
      }

      filled.forEach { data[$0] = [] }
      try Files.write(path, Array(JsonLayout.python(indent: 1, is_ascii: false).file(.object(data)).utf8))
   }

   /// Gives a copy's project manifest names of its own and notes which sample it came from.
   private func rename(_ path: String, _ name: String) throws
   {
      let text = try Files.text(path)
      let data = try JsonText.load(path)
      let layout = JsonLayout.of(text, .object(data))
      data["name"] = .string(GameNames.build(name))

      if let rom = data.child("rom")
      {
         rom["title"] = .string(GameNames.rom_title(name))
         rom["code"] = .string(GameNames.ROM_CODE)
      }

      let editor = data.child(GameTemplate.EDITOR) ?? JsonObject()
      editor["sample"] = ["id": .string(id), "version": .int(version)]
      data[GameTemplate.EDITOR] = .object(editor)
      try Files.write(path, Array(layout.file(.object(data)).utf8))
   }
}
