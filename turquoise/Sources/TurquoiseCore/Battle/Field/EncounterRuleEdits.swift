/// Who leads a party on the field, and what encounters run (Structure > Encounters). Changes run inside
/// `BattleProject.edit`.
public enum EncounterRuleEdits
{
   private static let LEAD_KEY = FieldRules.LEAD_KEY
   private static let GLOBAL_KIND = LogicOwners.GLOBAL_KIND
   private static let DEFAULT_LEAD = "the first party member that can battle (hit points above 0)"
   private static let DEFAULT_HOOK_MEMBER = "the lead"
   private static let PIPELINES = ["encounter_rate", "encounter_level"]

   /// The hooks of the effect code an encounter runs.
   public static let HOOKS = LogicSources.GLOBAL_HOOKS.filter(EffectHooks.ENCOUNTER_HOOKS.contains)

   /// The section's two rules.
   public enum Rule: String
   {
      /// Who leads.
      case lead = "when"

      /// Whose passive and held item run the encounter hooks.
      case hook_member = "hook_when"
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// A rule's expression, or nil for the engine's own rule.
   public static func rule(_ project: BattleProject, _ rule: Rule) -> String?
   {
      return project.section(LEAD_KEY)?.text(rule.rawValue)
   }

   /// A rule in words.
   public static func describe(_ project: BattleProject, _ rule: Rule) -> String
   {
      let own = rule == .lead ? DEFAULT_LEAD : DEFAULT_HOOK_MEMBER
      return self.rule(project, rule).map { "the first party member for which `\($0)` holds" } ?? own
   }

   /// An owner whose code an encounter runs.
   public struct Handler
   {
      public let kind: String
      public let name: String
      public let file: String
      public let hook: String
   }

   /// The code encounters run: the global rules, which run first, then the passives and items.
   public static func handlers(_ project: BattleProject) throws -> [Handler]
   {
      let found = try LogicOwners.rows(project).flatMap { row in
         try LogicOwners.handlers(project, "\(row.kind):\(row.name)")
            .filter { $0.member == "on" && HOOKS.contains($0.name) }
            .map { Handler(kind: row.kind, name: row.name, file: row.file, hook: $0.name) }
      }
      return found.filter { $0.kind == GLOBAL_KIND } + found.filter { $0.kind != GLOBAL_KIND }
   }

   /// Whether the ruleset states each of the encounters' pipelines.
   public static func pipelines(_ project: BattleProject) throws -> OrderedMap<String, Bool>
   {
      return OrderedMap(try PIPELINES.map { ($0, try !PipelineEdits.is_engine_default(project, $0)) })
   }

   public static func party_names(_ project: BattleProject) -> [String] { project.names_of("parties") }

   /// Which member of a party a rule picks: its place, or nil for none.
   public static func preview(_ project: BattleProject, _ party: String, _ rule: Rule = .lead) throws -> Int?
   {
      let compiled = try project.compiled()
      let members = try FieldActionEdits.party_records(project, party)
      let own = rule == .hook_member ? compiled.hook_lead_rule : FieldRules.NO_LEAD_RULE
      let number = own == FieldRules.NO_LEAD_RULE ? compiled.lead_rule : own

      guard number != FieldRules.NO_LEAD_RULE else
      {
         return members.isEmpty ? nil : 0
      }

      return try members.firstIndex { try CreaturePreview(compiled, $0).leads(by: number) }
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Makes a change; refuses it when the data was right before, or when what is wrong after it is the rules' own.
   private static func guarded(_ project: BattleProject, _ change: () -> Void) throws
   {
      let was_right = project.problem_now() == nil
      change()

      if let problem = project.problem_now(), was_right || problem.contains(": \(LEAD_KEY)")
      {
         throw DocumentError(problem)
      }
   }

   /// States a rule: the first member an expression holds for. Without an expression the engine's own rule counts.
   public static func set_rule(_ project: BattleProject, _ rule: Rule, _ given: String?) throws
   {
      let data = project.data_of(LEAD_KEY)
      let when = given?.trimmed ?? ""

      try guarded(project) {
         if when.isEmpty
         {
            data.child(LEAD_KEY)?.remove(rule.rawValue)

            if data.child(LEAD_KEY)?.count ?? 0 == 0
            {
               data.remove(LEAD_KEY)
            }
         }
         else
         {
            data.child_or_new(LEAD_KEY)[rule.rawValue] = .string(when)
         }
      }
   }

   /// Adds a global rule whose code runs with every encounter and does nothing yet. Says its source.
   @discardableResult
   public static func add_global_rule(_ project: BattleProject, _ given: String,
                                      label: String = "Add global rule") throws -> String
   {
      let name = given.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError("a global rule needs a name")
      }

      guard try !LogicOwners.rows(project, kind: GLOBAL_KIND).contains(where: { $0.name == name }) else
      {
         throw DocumentError("there is already a global rule \(JsonText.repr(name))")
      }

      let source = try LogicOwners.add(project, GLOBAL_KIND, name, label: label)
      let tree = try LogicOwners.tree(project, "\(GLOBAL_KIND):\(name)")
      tree.array_or_new("handlers").append(["on": .string(HOOKS[0]), "body": []])
      try LogicOwners.set_tree(project, "\(GLOBAL_KIND):\(name)", tree, label: label)
      return source
   }
}
