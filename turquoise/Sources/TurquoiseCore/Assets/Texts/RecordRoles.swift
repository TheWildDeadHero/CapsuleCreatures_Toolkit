/// Reads which values of a party member the texts of a game can show, from its battle data. The battle data itself is
/// checked where it is edited: what is wrong in it is left out here.
enum RecordRoles
{
   private static let LAYOUT = "monster_layout"

   /// Roles older layouts name without a shape: bits of an element, and elements.
   private static let OLD_ROLES = ["owner_secret": (16, 1), "friendship": (8, 1), "form": (8, 1), "nicknamed": (1, 1),
                                   "owner_name": (8, 12), "capture_device": (32, 1)]
   private static let STAT_ROLES: Set = ["stat_genes", "stat_training", "stat_awaken"]
   private static let MOVE_ROLES: Set = ["moves", "pp", "pp_ups"]

   /// The battle data a scripts manifest names; without any the engine's own roles.
   static func read(_ scripts: JsonObject, at path: String) throws -> ScriptBattle
   {
      var known = ScriptBattle()

      guard let relative = scripts.text("battle") else
      {
         return known
      }

      let battle: JsonObject
      let file = Files.join(Files.folder(of: path), relative)

      do
      {
         battle = try BattleManifest.read(file, ManifestSources())
      }
      catch
      {
         throw ScriptError("cannot read battle manifest \(file): \(words(for: error))")
      }

      let layout = battle.child(LAYOUT)
      let entries = layout?.array("roles") ?? battle.array(LAYOUT)
      let (stats, moves) = (battle.array("stats")?.count, layout?.integer("move_slots"))
      let engine = known.roles

      known.party_size = layout?.integer("party_size") ?? known.party_size
      known.has_layout = true
      known.roles = (entries?.items ?? []).compactMap { entry in
         role(entry, engine) { name in STAT_ROLES.contains(name) ? stats : MOVE_ROLES.contains(name) ? moves : nil }
      }
      return known
   }

   private static func role(_ entry: Json, _ engine: [ScriptBattle.Role], count: (String) -> Int?) -> ScriptBattle.Role?
   {
      let fields = entry.object

      if let name = fields?.text("custom"), let width = fields?.integer("width")
      {
         return ScriptBattle.Role(name: name, id: 0, width: width, count: fields?.integer("count") ?? 1)
      }

      guard let name = entry.text ?? fields?.text("role") else
      {
         return nil
      }

      if let (width, count) = OLD_ROLES[name]
      {
         return ScriptBattle.Role(name: name, id: 0, width: width, count: count)
      }

      return engine.first { $0.name == name }.map {
         ScriptBattle.Role(name: name, id: $0.id, width: fields?.integer("width") ?? $0.width,
                           count: fields?.integer("count") ?? count(name) ?? $0.count)
      }
   }
}
