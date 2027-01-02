/// The field profile a project names.
enum FieldProfileFile
{
   private static let KEY = "field"
   private static let FILE = "reference/field.json"
   private static let ENGINE_FILE = "src/overworld/field_default.json"

   static func path(_ project: Document) throws -> String?
   {
      if project.data[KEY].is_null
      {
         return nil
      }

      guard let relative = project.data.text(KEY), !relative.isEmpty else
      {
         throw DocumentError("\(JsonText.repr(KEY)) must be a path relative to the game folder")
      }

      return Files.join(ProjectManifest.game_folder(project.path), relative)
   }

   /// The game's own profile, to change; nil: it uses the engine's.
   static func open(_ project: Document) throws -> Document?
   {
      return try path(project).map { path in
         do
         {
            return try Document.open(path, schema: FieldFormat.SCHEMA)
         }
         catch
         {
            throw DocumentError("cannot read \(path): \(words(for: error))")
         }
      }
   }

   /// The profile of games that name none.
   static func engine_profile(_ engine: String) throws -> JsonObject
   {
      return try JsonText.load(Files.join(engine, ENGINE_FILE))
   }

   /// Gives the game its own profile, a copy of the engine's, and names it in the project (one undo step).
   @discardableResult
   static func give_own(_ project: Document, engine: String) throws -> String
   {
      guard project.data[KEY].is_null else
      {
         throw DocumentError("the project names a field profile already: \(project.data[KEY].words)")
      }

      let data = try engine_profile(engine)
      let path = Files.join(ProjectManifest.game_folder(project.path), FILE)

      guard !Files.exists(path) else
      {
         throw DocumentError("\(path) exists: name it in the project, or move it")
      }

      do
      {
         try Files.write(path, Array(JsonLayout.python(indent: 1, is_ascii: false).file(.object(data)).utf8))
      }
      catch
      {
         throw DocumentError("cannot write \(path): \(words(for: error))")
      }

      try project.edit("Name the field profile") { project.data[KEY] = .string(FILE) }
      return path
   }
}
