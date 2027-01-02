/// The names effect logic compares what a battle is about with: encounter methods, map kinds, battle kinds and times of
/// day (Structure > Battle context).
final class BattleContextPanel: StructurePanel
{
   /// What effect code calls the value it compares with a list's names.
   private static let READS = ["encounter_methods": "field.encounter_method", "map_kinds": "field.map_kind",
                               "battle_kinds": "field.battle_kind", "times_of_day": "field.time_of_day"]

   private static let MARK: Character = ","

   /// What the last change or the last look at a world said.
   private var check = ""

   override var id: String { "battle_context" }
   override var title: String { "Battle context" }

   override var note: String
   {
      return "The game fills a battle's context when it sets the battle up (battle::Setup::context: the " +
             "encounter method that started it, the map's kind, its kind of battle); effect logic compares it " +
             "with these names, a recruit device's logic for example (`if field.map_kind == deep { recruit " +
             "holder 35; }`). The time of day is the game's clock. Encounter methods and map kinds are the " +
             "world's, in its order. Changing one name in its place renames it: the logic and the plugins' data " +
             "naming it follow; a name still in use cannot be taken out."
   }

   override func content() -> [Node]
   {
      return BattleContext.LISTS.map(list) + [
         .row(.button("Copy from a world…") { [weak self] in self?.copy_from_world() }
                 .with(tip: "Fill the encounter methods and map kinds from a world manifest")),
         .label(check),
      ]
   }

   private func list(_ key: String) -> Node
   {
      let read = BattleContextPanel.READS[key] ?? key
      let names = BattleContextEdits.names(project, key)
      let is_given = BattleContextEdits.is_given(project, key)

      return .row(
         .text("\(key) (\(read))", names.joined(separator: "\(BattleContextPanel.MARK) "),
               placeholder: is_given ? "" : "none") { [weak self] in self?.enter(key, $0) }
            .with(key: key, tip: "Names in order, comma separated (\(read) == NAME)", fills: true),
         .button("Clear") { [weak self] in self?.clear(key) }
            .with(key: "clear \(key)", tip: "Take the list out", enabled: is_given))
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enter(_ key: String, _ text: String)
   {
      let values = text.split(separator: BattleContextPanel.MARK).map { String($0).trimmed }.filter { !$0.isEmpty }
      let before = BattleContextEdits.names(project, key)

      guard values != before || !BattleContextEdits.is_given(project, key) && !values.isEmpty else
      {
         refresh()
         return
      }

      var followed: [String] = []

      guard change("Battle context \(key)", { followed = try BattleContextEdits.set(project, key, values) }) else
      {
         return
      }

      if let pair = BattleContextEdits.renamed_pair(before, values)
      {
         let is_shared = BattleContextEdits.WORLD_LISTS.contains(key)
         check = "Renamed \(pair.old) to \(pair.new): \(followed.count) place(s) naming it followed." +
                 (is_shared ? " The world names its own list: rename it there too." : "")
         refresh()
      }
   }

   private func clear(_ key: String)
   {
      change("Clear battle context \(key)") { _ = try BattleContextEdits.set(project, key, nil) }
   }

   private func copy_from_world()
   {
      guard let path = host.open_file(FileQuestion("World manifest", ["json"],
                                                   folder: Files.folder(of: project.battle.path))) else
      {
         return
      }

      do
      {
         let world = try BattleContextEdits.world(at: path)
         change("Battle context from the world") { _ = try BattleContextEdits.take(project, from: world) }
         let differences = BattleContextEdits.differences(project, from: world)
         check = differences.isEmpty ? "The battle context agrees with the world."
                                     : differences.joined(separator: "; ")
      }
      catch
      {
         check = words(for: error)
      }

      refresh()
   }
}
