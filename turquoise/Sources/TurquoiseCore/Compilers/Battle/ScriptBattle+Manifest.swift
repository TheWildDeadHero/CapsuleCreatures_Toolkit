/// What scripts take from a battle manifest, read without compiling the battle (the readers of the engine's
/// tools/script_compiler.py: load_record_layout() and those after it).
extension ScriptBattle
{
   /// The most inputs a way to combine creatures takes on any console.
   private static let MAX_INPUTS = BattlePlatform.ROOMY.max_combine_inputs

   /// Reads the names, roles and records.
   /// - Parameters:
   ///   - path: the battle manifest.
   ///   - sources: unsaved manifests, read in place of their files.
   public init(_ path: String, _ sources: ManifestSources = ManifestSources()) throws
   {
      let battle = try ScriptBattle.manifest(path, sources)
      let structure = Files.name(of: battle.text("structure") ?? "")
      try read_layout(battle, structure)

      items = battle.objects("items").map { $0["name"].words }
      shops = battle.objects("shops").map { $0["name"].words }

      field_effects = try ScriptBattle.reading("cannot read the field effects of \(path)") {
         try FieldRules.field_effects(battle[FieldRules.FIELD_EFFECTS_KEY], structure).map {
            FieldEffect(name: $0.name, label: $0.label, expiry: $0.expiry, unit: $0.unit_id, stacking: $0.stack_id,
                        flags: $0.flags)
         }
      }
      field_actions = try ScriptBattle.reading("cannot read the field actions of \(path)") {
         try FieldActions.records(battle[FieldActions.FIELD_ACTIONS_KEY], structure).map {
            FieldAction(name: $0.name, label: $0.label, target: .init(rawValue: $0.target) ?? .none,
                        target_name: $0.target_name ?? "", script: $0.script, question: $0.ask ? $0.question : nil,
                        requirement: $0.requires ?? "")
         }
      }
      let methods = try ScriptBattle.reading("cannot read the combination methods of \(path)") {
         try CombineRecord.records(battle[CombineRecord.COMBINE_KEY], max_inputs: ScriptBattle.MAX_INPUTS, structure)
      }
      combine_methods = methods.map {
         CombineMethod(name: $0.name, inputs: $0.min...$0.max, offers_results: $0.offers,
                       takes_from_boxes: $0.from_boxes, are_items: $0.records.map { $0 == nil })
      }
      step_effects = try ScriptBattle.reading("cannot read the step effects of \(path)") {
         let messages = BattleMessages.declared_messages(battle.child("messages") ?? JsonObject())
         return try FieldRules.step_effects(battle[FieldRules.STEP_EFFECTS_KEY], messages, structure).map {
            StepEffect(name: $0.name, label: $0.label, every: $0.every, script: $0.script, damage: $0.damage_id,
                       messages: $0.message_ids)
         }
      }
      try read_eggs(battle, path, structure)
      let called = try ScriptBattle.reading("cannot read the calls of \(path)") { try CallNames(battle, structure) }
      calls.lists = called.lists
      calls.methods = called.methods.map { ($0.name, $0.incoming) }
      calls.scripts = Dictionary(called.scripts.entries.compactMap { event, script in
         script.text.map { (event, $0) }
      }) { $1 }
      expressions = CombineRecord.expression_texts(battle[CombineRecord.COMBINE_KEY]) + BattleNursery.texts(battle) +
                    called.texts
   }

   /// Reads the battle manifest a scripts manifest names; without one scripts know the engine's own roles.
   /// - Parameter path: the scripts manifest's file.
   init(of scripts: JsonObject, at path: String, _ sources: ManifestSources = ManifestSources()) throws
   {
      guard let battle = scripts.text("battle") else
      {
         self.init()
         return
      }

      try self.init(Files.join(Files.folder(of: path), battle), sources)
   }

   /// The roles alone, which are all that field texts need.
   init(roles_of scripts: JsonObject, at path: String) throws
   {
      self.init()

      if let name = scripts.text("battle")
      {
         let battle = try ScriptBattle.manifest(Files.join(Files.folder(of: path), name), ManifestSources())
         try read_layout(battle, Files.name(of: battle.text("structure") ?? ""))
      }
      else if let name = scripts.text("record_layout")
      {
         try self.init(record_layout: Files.join(Files.folder(of: path), name))
      }
   }

   private static let LAYOUT_SCHEMA = "capsule.record-layout/1"
   private static let LAYOUT_KEYS: Set = ["schema", "editor", "stats", "monster_layout"]

   /// The roles of a game without battle data (the engine's tools/layout_compiler.py), checked with the widest limits:
   /// the build checks its own console's.
   public init(record_layout path: String) throws
   {
      self.init()

      do
      {
         let data = try JsonText.load(path)
         try BattleChecks.keys(.object(data), ScriptBattle.LAYOUT_KEYS, path)

         guard data.text("schema") == ScriptBattle.LAYOUT_SCHEMA else
         {
            throw ManifestError("\(path): schema must be \(ScriptBattle.LAYOUT_SCHEMA)")
         }

         guard let stats = data.array("stats"), stats.count > 0, stats.texts.count == stats.count else
         {
            throw ManifestError("\(path): stats must list the stat names (the per-stat roles' elements)")
         }

         guard stats.count <= BattlePlatform.ROOMY.max_stats else
         {
            throw ManifestError("\(path): \(stats.count) stats, this platform's engine holds at most " +
                                "\(BattlePlatform.ROOMY.max_stats)")
         }

         var limits = ScriptBattle.layout_limits(stat_count: stats.count)
         limits.is_battle = false
         use(try RecordLayout(data["monster_layout"], "\(path): monster_layout", limits))
      }
      catch
      {
         throw ScriptError(TurquoiseCore.words(for: error))
      }
   }

   private static func manifest(_ path: String, _ sources: ManifestSources) throws -> JsonObject
   {
      return try reading("cannot read battle manifest \(path)") { try BattleManifest.read(path, sources) }
   }

   /// Puts where something was read before what is wrong with it.
   private static func reading<Value>(_ what: String, _ read: () throws -> Value) throws -> Value
   {
      do
      {
         return try read()
      }
      catch
      {
         throw ScriptError("\(what): \(TurquoiseCore.words(for: error))")
      }
   }

   private mutating func read_layout(_ battle: JsonObject, _ structure: String) throws
   {
      let limits = ScriptBattle.layout_limits(stat_count: battle.array("stats")?.count)

      do
      {
         use(try RecordLayout(battle["monster_layout"], "\(structure): monster_layout", limits))
      }
      catch
      {
         throw ScriptError(TurquoiseCore.words(for: error))
      }
   }

   private static func layout_limits(stat_count: Int?) -> RecordLayout.Limits
   {
      var limits = RecordLayout.Limits(record_bytes: BattlePlatform.ROOMY.max_record_bytes,
                                       party_size: BattlePlatform.ROOMY.max_party_size)
      limits.stat_count = stat_count ?? limits.stat_count
      return limits
   }

   private mutating func use(_ layout: RecordLayout)
   {
      roles = layout.roles.compactMap { name in
         layout.role_info(name).map { Role(name: name, id: $0.id, width: $0.width, count: $0.count) }
      }
      party_size = layout.party_size
      has_layout = true
   }

   private mutating func read_eggs(_ battle: JsonObject, _ path: String, _ structure: String) throws
   {
      let section = battle.child(BattleEggs.EGGS_KEY)
      eggs.has_eggs = section != nil
      eggs.hatch_script = section?.text("hatch_script")
      eggs.nurseries = try ScriptBattle.reading("cannot read the eggs of \(path)") {
         try BattleNursery.sources(battle, structure).map(\.name)
      }
   }
}
