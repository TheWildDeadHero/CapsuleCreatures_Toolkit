/// The game's eggs (Structure > Nursery) and which systems take them. Changes run inside `BattleProject.edit`; the
/// engine's words refuse one that leaves the battle data broken.
public enum EggEdits
{
   private static let SECTION_KEY = BattleEggs.EGGS_KEY
   private static let ALLOW_KEY = BattleEggs.ALLOW_EGGS
   private static let TRANSFER_KEY = BattleEggs.TRANSFER_EGGS_KEY

   public static let DEFAULT_NAME = BattleEggs.DEFAULT_EGG_NAME
   public static let MAX_NAME_CHARS = BattleEggs.MAX_NAME_CHARS

   /// What a build without an egg role may do with an egg from another game; it refuses it by itself.
   public static let TRANSFER_RULES = BattleEggs.TRANSFER_EGGS

   /// The variable the hatch script reads: which member of the party hatches.
   public static let MEMBER_VARIABLE = ScriptBattle.Eggs.MEMBER

   /// The keys of the section, in the order the page shows them.
   public enum Key: String, CaseIterable
   {
      case role
      case counter
      case cycles_field
      case step_effect
      case hatch_script
      case name
      case sprite
      case sprite_field

      /// Whether the engine needs it.
      var is_needed: Bool { [.role, .counter, .cycles_field, .step_effect].contains(self) }
   }

   /// The section with the engine's values for what it leaves out; empty is none.
   public struct Row
   {
      /// The roles that say what is an egg and count its steps.
      public let role: String
      public let counter: String

      /// The species field with the cycles until it hatches, and the step effect that counts them.
      public let cycles_field: String
      public let step_effect: String
      public let hatch_script: String
      public let name: String
      public let sprite: String
      public let sprite_field: String
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func is_stated(_ project: BattleProject) -> Bool { project.section(SECTION_KEY) != nil }

   /// The section, or nil when the game has no eggs.
   public static func row(_ project: BattleProject) -> Row?
   {
      return project.section(SECTION_KEY).map { eggs in
         let text = { (key: Key) in eggs.text(key.rawValue) ?? "" }
         return Row(role: text(.role), counter: text(.counter), cycles_field: text(.cycles_field),
                    step_effect: text(.step_effect), hatch_script: text(.hatch_script),
                    name: text(.name).isEmpty ? DEFAULT_NAME : text(.name), sprite: text(.sprite),
                    sprite_field: text(.sprite_field))
      }
   }

   /// The roles that may say what is an egg or count its steps: the layout's own stored ones with one element.
   public static func role_choices(_ project: BattleProject) -> [String]
   {
      return RecordEdits.rows(project).filter { $0.kind == .custom && $0.count == 1 && $0.stored }.compactMap(\.name)
   }

   /// The most steps an egg's counter holds; 0 while the section names no role for it.
   public static func counter_max(_ project: BattleProject) -> Int
   {
      guard let counter = row(project)?.counter, role_choices(project).contains(counter) else
      {
         return 0
      }

      return RecordEdits.role_max(project, counter)
   }

   /// The species fields the cycles and the egg's look may come from.
   public static func field_choices(_ project: BattleProject) -> [String] { SpeciesFieldEdits.names(project) }

   /// The step effects that may count the cycles.
   public static func step_choices(_ project: BattleProject) -> [String] { StepEffectEdits.names(project) }

   /// The game's scripts that may run when an egg hatches.
   public static func script_choices(_ project: BattleProject) -> [String] { StepEffectEdits.script_choices(project) }

   /// A way to combine creatures that gives eggs, and the steps of a cycle of its eggs.
   public struct Method: Equatable
   {
      public let name: String
      public let steps: Int
   }

   public static func methods(_ project: BattleProject) -> [Method]
   {
      return CombineEdits.methods(project).filter { $0.text("delivery") == CombineEdits.DELIVERIES[1] }.map {
         Method(name: $0["name"].words, steps: $0.integer("cycle_steps") ?? CombineMethod.DEFAULT_CYCLE_STEPS)
      }
   }

   /// A species' eggs as its page shows them.
   public struct SpeciesEggs
   {
      /// The field with its cycles, the cycles and the most the field holds.
      public let cycles_field: String
      public let cycles: Int
      public let max: Int

      /// The steps an egg of it counts from, for each method that gives eggs.
      public let steps: [Method]

      /// The field with its egg's look (empty for none), the look and the most the field holds.
      public let look_field: String
      public let look: Json
      public let look_max: Int
      public let sprite: String
   }

   public static func species(_ project: BattleProject, _ name: String) throws -> SpeciesEggs?
   {
      guard let row = row(project) else
      {
         return nil
      }

      let values = try SpeciesFieldEdits.values(project, of: name)

      guard let field = values.last(where: { $0.name == row.cycles_field }) else
      {
         return nil
      }

      let look = values.last { $0.name == row.sprite_field }
      let cycles = field.value.integer ?? 0
      return SpeciesEggs(cycles_field: row.cycles_field, cycles: cycles, max: field.max,
                         steps: methods(project).map { Method(name: $0.name, steps: cycles * $0.steps) },
                         look_field: look == nil ? "" : row.sprite_field, look: look?.value ?? 0,
                         look_max: look?.max ?? 0, sprite: row.sprite)
   }

   // -- the section --------------------------------------------------------------------------------------------------

   /// The first name with one of some words in it, else the first one; none is refused.
   static func pick(_ names: [String], _ hints: [String], _ what: String) throws -> String
   {
      let hinted = hints.lazy.compactMap { hint in names.first { $0.contains(hint) } }.first

      guard let found = hinted ?? names.first else
      {
         throw DocumentError("eggs and the nursery need \(what)")
      }

      return found
   }

   /// What a new section names: what sounds like eggs, else the first ones.
   public struct Defaults
   {
      public let role: String
      public let counter: String
      public let cycles_field: String
      public let step_effect: String
   }

   public static func defaults(_ project: BattleProject) throws -> Defaults
   {
      let roles = role_choices(project)
      let role = try pick(roles, ["egg"], "a custom role of one element for the egg role (Structure > Record)")

      return Defaults(role: role, counter: try pick(roles.filter { $0 != role }, ["hatch", "counter"],
                                                    "a second custom role for the hatch counter"),
                      cycles_field: try pick(field_choices(project), ["hatch", "cycle"],
                                             "a species field for the hatch cycles"),
                      step_effect: try pick(step_choices(project), ["egg", "hatch"],
                                            "a step effect for the egg cycles (Structure > Step effects)"))
   }

   private static func check(_ project: BattleProject, _ key: Key, _ value: String) throws
   {
      let choices: [String]

      switch key
      {
         case .role, .counter:
            choices = role_choices(project)

         case .cycles_field, .sprite_field:
            choices = field_choices(project)

         case .step_effect:
            choices = step_choices(project)

         case .hatch_script:
            choices = script_choices(project)

         case .name, .sprite:
            return
      }

      guard choices.contains(value) else
      {
         throw DocumentError("eggs \(key.rawValue): one of \(BattleEditing.listed(choices)) (got " +
                             "\(JsonText.repr(value)))")
      }
   }

   /// Gives the game eggs.
   public static func enable(_ project: BattleProject, _ given: Defaults) throws
   {
      guard !is_stated(project) else
      {
         throw DocumentError("the structure states eggs already")
      }

      let values: [(Key, String)] = [(.role, given.role), (.counter, given.counter),
                                     (.cycles_field, given.cycles_field), (.step_effect, given.step_effect)]
      try values.forEach { try check(project, $0, $1) }

      try project.guarded {
         project.data_of(SECTION_KEY)[SECTION_KEY] = .object(JsonObject(values.map { ($0.rawValue, .string($1)) }))
      }
   }

   /// Takes the eggs out of the game, unless a way to combine creatures gives some.
   public static func disable(_ project: BattleProject) throws
   {
      guard is_stated(project) else
      {
         return
      }

      if let method = methods(project).first
      {
         throw DocumentError("combination method \(JsonText.repr(method.name)) delivers eggs: change its delivery " +
                             "first")
      }

      try project.guarded { project.data_of(SECTION_KEY).remove(SECTION_KEY) }
   }

   /// Writes one value of the section; nothing takes one out that the engine does not need.
   public static func set(_ project: BattleProject, _ key: Key, _ given: String?) throws
   {
      guard let eggs = project.section(SECTION_KEY) else
      {
         throw DocumentError("the structure states no eggs")
      }

      let value = given?.trimmed ?? ""

      guard !value.isEmpty || !key.is_needed else
      {
         throw DocumentError("eggs \(key.rawValue): the engine needs it")
      }

      guard key != .name || value.unicodeScalars.count <= MAX_NAME_CHARS else
      {
         throw DocumentError("an egg's name is at most \(MAX_NAME_CHARS) letters")
      }

      if !value.isEmpty
      {
         try check(project, key, value)
      }

      let is_own = value.isEmpty || key == .name && value == DEFAULT_NAME
      try project.guarded { eggs.set(key.rawValue, is_own ? .none : .some(.string(value))) }
   }

   // -- the systems that take eggs -----------------------------------------------------------------------------------

   /// A system of the engine that refuses eggs unless a flag allows them, by its key in the manifests.
   public enum System: String, CaseIterable
   {
      case rules
      case recruit
      case lead
      case transformation

      /// The lists whose entries each have the flag.
      case field_actions
      case items
      case combine_methods
      case step_effects

      /// What the page calls it.
      public var label: String
      {
         switch self
         {
            case .rules: return "battle setup"
            case .recruit: return "recruitment"
            case .lead: return "encounter lead"
            case .transformation: return "transformation"
            case .field_actions: return "field action"
            case .items: return "item"
            case .combine_methods: return "combination method"
            case .step_effects: return "step effect"
         }
      }

      /// Whether it is one section with one flag.
      public var is_section: Bool { [.rules, .recruit, .lead, .transformation].contains(self) }

      /// Whether its section may be made for the flag alone.
      var may_be_made: Bool { self == .rules || self == .lead }
   }

   /// A flag; the name is the entry's, or empty for a section.
   public struct Refusal
   {
      public let system: System
      public let name: String
      public let takes_eggs: Bool

      public var label: String { system.label }
   }

   /// Every system that has a flag here.
   public static func refusals(_ project: BattleProject) -> [Refusal]
   {
      return System.allCases.flatMap { system -> [Refusal] in
         let key = system.rawValue

         guard !system.is_section else
         {
            let given = project.section(key)
            return given == nil && !system.may_be_made
               ? [] : [Refusal(system: system, name: "", takes_eggs: given?[ALLOW_KEY].flag == true)]
         }

         return project.rows(key).compactMap { entry in
            entry.text("name").map { Refusal(system: system, name: $0, takes_eggs: entry[ALLOW_KEY].flag == true) }
         }
      }
   }

   /// The object a system's flag is in; nil for a section that is not there.
   private static func holder(_ project: BattleProject, _ system: System, _ name: String) throws -> JsonObject?
   {
      guard !system.is_section else
      {
         return project.section(system.rawValue)
      }

      guard let found = project.rows(system.rawValue).first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no \(system.label) \(JsonText.repr(name))")
      }

      return found
   }

   /// Whether a system, or an entry of one, takes eggs.
   public static func takes_eggs(_ project: BattleProject, _ system: System, _ name: String = "") throws -> Bool
   {
      return try holder(project, system, name)?[ALLOW_KEY].flag == true
   }

   /// Writes whether a system, or an entry of one, takes eggs.
   public static func set_takes_eggs(_ project: BattleProject, _ system: System, _ name: String = "",
                                     _ is_on: Bool) throws
   {
      let found = try holder(project, system, name)

      guard found != nil || !is_on || system.may_be_made else
      {
         throw DocumentError("the structure states no \(system.rawValue) section (\(system.label))")
      }

      try project.guarded {
         guard is_on else
         {
            found?.remove(ALLOW_KEY)
            return
         }

         let holder = found ?? JsonObject()
         holder[ALLOW_KEY] = true

         if found == nil
         {
            project.data_of(system.rawValue)[system.rawValue] = .object(holder)
         }
      }
   }

   /// What the game does with an egg from another game it has no egg role for.
   public static func transfer_rule(_ project: BattleProject) -> String
   {
      let rule = project.data_of(TRANSFER_KEY).text(TRANSFER_KEY)
      return rule.flatMap { TRANSFER_RULES.contains($0) ? $0 : nil } ?? TRANSFER_RULES[0]
   }

   public static func set_transfer_rule(_ project: BattleProject, _ rule: String) throws
   {
      guard TRANSFER_RULES.contains(rule) else
      {
         throw DocumentError("\(TRANSFER_KEY): one of \(BattleChecks.listed(TRANSFER_RULES))")
      }

      try project.guarded {
         project.structure.data.set(TRANSFER_KEY, rule == TRANSFER_RULES[0] ? .none : .some(.string(rule)))
      }
   }
}
