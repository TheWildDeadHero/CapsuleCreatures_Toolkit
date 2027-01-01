/// Makes a bestiary for a game that has none.
enum BestiaryCreation
{
   /// Where a new one is written, from the game's folder.
   static let FILE = "data/bestiary.json"

   /// Its dex of every entry.
   static let DEX = "national"

   /// The project manifest's key that names it.
   static let PROJECT_KEY = "bestiary"
   static let LABEL = "New bestiary"

   /// Makes a bestiary with an entry for each species of the battle data and names it in the project manifest, as one
   /// undo step of that. Neither is saved.
   /// - Parameters:
   ///   - relative: the new file, from the game's folder.
   ///   - is_taken: whether an open document has a path.
   static func create(_ project: Document, _ files: GameManifests, _ relative: String = FILE, is_filled: Bool = true,
                      is_taken: (String) -> Bool, engine: @escaping () throws -> String) throws -> Bestiary
   {
      guard project.data[PROJECT_KEY].is_null else
      {
         throw DocumentError("\(Files.name(of: project.path)) names a bestiary already " +
                             "(\(project.data[PROJECT_KEY].words))")
      }

      let folder = ProjectManifest.game_folder(project.path)
      let path = Files.join(folder, relative)

      guard PlainPath.is_inside(path, folder) else
      {
         throw DocumentError("\(relative): the bestiary goes inside the game folder")
      }

      guard !Files.exists(path), !is_taken(path) else
      {
         throw DocumentError("\(relative) exists already")
      }

      let data = JsonObject([("schema", .string(BestiaryFormat.SCHEMA)), ("entries", []),
                             ("dexes", [["name": .string(DEX), "entries": .string(BestiaryFormat.ALL_ENTRIES)]]),
                             ("parameters", []), ("areas", []), ("functions", []), ("values", .object(JsonObject()))])
      let made = Bestiary(project: project, file: try Document(data: data, path: path, schema: BestiaryFormat.SCHEMA),
                          files: files, engine: engine)

      if made.world_path != nil
      {
         let habitat = Json.string(BestiaryFormat.FunctionKind.habitat.rawValue)
         data["functions"] = [["name": habitat, "kind": habitat]]
      }

      var keys: [String] = []

      for species in is_filled ? try made.species_names() : []
      {
         keys.append(Bestiary.key(for: species, taken: keys))
         data.array("entries")?.append(["key": .string(keys[keys.count - 1]), "species": .string(species)])
      }

      if keys.isEmpty
      {
         data["entries"] = [["key": "entry_1"]]
      }

      try project.edit(LABEL)
      {
         project.data[PROJECT_KEY] = .string(Files.relative(path, to: folder))
         try made.check()
      }

      made.file.mark_unsaved()
      return made
   }
}
