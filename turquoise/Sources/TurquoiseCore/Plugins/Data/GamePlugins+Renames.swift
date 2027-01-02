/// Following renames in the battle data.
extension GamePlugins
{
   /// Follows a rename into the data plugins keep on the game's records, then through the steps plugins add themselves.
   /// Both change the battle project's documents and the ones it follows into, in the step open now.
   /// - Returns: the places that name the entry; without a new name nothing changes.
   func follow(_ project: BattleProject, _ rename: BattleProject.Rename) throws -> [String]
   {
      var found: [String] = []

      if let kind = PluginData.BATTLE_KINDS[rename.kind]
      {
         let data = PluginData(document.path, registry.connectors, project.files)
         found += try data.follow_rename(kind, rename.old, to: rename.new, rename.label)
      }

      return try found + (registry.has_rename_hooks ? run_hooks(project, rename) : [])
   }

   /// Lets the plugins' own code look, and takes over what it changed.
   private func run_hooks(_ project: BattleProject, _ rename: BattleProject.Rename) throws -> [String]
   {
      let question = question("rename", [("kind", .string(rename.kind)), ("old", .string(rename.old)),
                                         ("new", .optional(rename.new)), ("label", .string(rename.label))])
      let sources = question.child_or_new("sources")
      project.files.changed.forEach { sources[$0.path] = .object($0.data) }
      let answer = try ask_now(question).object ?? JsonObject()

      for change in answer.array("changed")?.arrays ?? []
      {
         guard rename.new != nil, change.count == PluginAnswer.CHANGE_PARTS,
               let path = change[PluginAnswer.PATH].text, let data = change[PluginAnswer.DATA].object else
         {
            continue
         }

         let document = try project.files.document(path)
         try document.edit(rename.label) { document.data.replace(with: data) }
      }

      return answer.texts("places")
   }

   /// The parts of a changed file in an answer: its path, its schema and its data.
   private enum PluginAnswer
   {
      static let PATH = 0
      static let DATA = 2
      static let CHANGE_PARTS = 3
   }
}
