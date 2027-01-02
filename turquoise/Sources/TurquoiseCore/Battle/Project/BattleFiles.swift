/// The game's files as a rename in battle data follows into them: its own documents first, then those other pages have
/// open, then the files.
final class BattleFiles: PluginStore
{
   private unowned let project: BattleProject
   private let files = ReadFiles()

   init(_ project: BattleProject)
   {
      self.project = project
   }

   func find(_ path: String) -> Document?
   {
      let place = Files.real_path(path)
      return project.edited_documents.first { Files.real_path($0.path) == place } ?? project.neighbours?.find(path)
   }

   func document(_ path: String) throws -> Document
   {
      let place = Files.real_path(path)
      return try project.edited_documents.first { Files.real_path($0.path) == place }
             ?? project.follower(path, schema: PluginFiles.schema(of: path))
   }

   var changed: [Document]
   {
      let own = project.edited_documents
      return own + (project.neighbours?.changed ?? []).filter { other in !own.contains { $0 === other } }
   }

   func read(_ path: String) throws -> JsonObject
   {
      return try find(path)?.data ?? project.neighbours?.read(path) ?? files.read(path)
   }
}
