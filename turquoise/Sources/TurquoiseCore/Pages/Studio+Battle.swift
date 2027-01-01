/// What the Battle page and the other pages need of each other: renames follow from one into the others, and each reads
/// the others' unsaved changes.
extension Studio
{
   func connect_battle()
   {
      battle.neighbours = plugins
      battle.rename_hooks = [{ [weak self] in try self?.plugins.follow($0, $1) ?? [] }]
      battle.open_scripts = scripts.open_sources
      battle.make_battle_data = { [weak self] in self?.new_battle_data() }
      battle.show_code_page = { [weak self] in
         guard let self, project.file != nil else
         {
            self?.on_status("This battle data is not inside a game (no reference/project.json): nothing to open.")
            return
         }

         show_page(project.id)
         project.show(ProjectPage.Part.CODE_PAGE)
      }

      scripts.open_battle = { [weak self] in self?.battle.project }
      world.open_battle = { [weak self] in self?.battle.project }
   }
}
