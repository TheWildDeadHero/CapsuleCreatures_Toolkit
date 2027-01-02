/// What a game's scripts take from its battle manifest: names, roles, and the things that bring their own scripts and
/// variables.
public struct ScriptBattle
{
   /// A role of a party record.
   public struct Role: Equatable
   {
      public let name: String
      public let id: Int

      /// Bits of an element, and how many elements it has.
      public let width: Int
      public let count: Int

      public init(name: String, id: Int, width: Int, count: Int)
      {
         self.name = name
         self.id = id
         self.width = width
         self.count = count
      }
   }

   /// A timed effect of the field. It counts down in a variable of its own.
   public struct FieldEffect
   {
      public let name: String
      public let label: String

      /// The message when it ends.
      public let expiry: String?

      /// The engine's numbers for its unit, how it stacks, and its flags.
      public let unit: Int
      public let stacking: Int
      public let flags: Int

      public init(name: String, label: String, expiry: String?, unit: Int, stacking: Int, flags: Int)
      {
         self.name = name
         self.label = label
         self.expiry = expiry
         self.unit = unit
         self.stacking = stacking
         self.flags = flags
      }

      var variable: String { "field_effect_\(name)" }
      var end_script: String { "field_effect_end_\(name)" }
   }

   /// An effect that runs every few steps. It counts them in a variable of its own.
   public struct StepEffect
   {
      public let name: String
      public let label: String
      public let every: Int

      /// The script that runs when it did something.
      public let script: String?

      /// The engine's numbers for its damage and its messages.
      public let damage: Int
      public let messages: [Int]

      public init(name: String, label: String, every: Int, script: String?, damage: Int, messages: [Int])
      {
         self.name = name
         self.label = label
         self.every = every
         self.script = script
         self.damage = damage
         self.messages = messages
      }

      var variable: String { "step_effect_\(name)" }
   }

   /// Something party members can do in the field.
   public struct FieldAction
   {
      /// What it can be used on, in the engine's order, with the world's list that names it.
      public enum Target: String, CaseIterable
      {
         case none, behavior, object, tag

         var list: String { ["", "behaviors", "object_kinds", "map_tags"][number] }
         var number: Int { Target.allCases.firstIndex(of: self) ?? 0 }
      }

      public let name: String
      public let label: String
      public let target: Target
      public let target_name: String
      public let script: String

      /// The question before its script runs, or nil when it asks none.
      public let question: String?

      /// Its requirements, an expression.
      public let requirement: String

      public init(name: String, label: String, target: Target, target_name: String, script: String, question: String?,
                  requirement: String)
      {
         self.name = name
         self.label = label
         self.target = target
         self.target_name = target_name
         self.script = script
         self.question = question
         self.requirement = requirement
      }

      var asking_script: String { "field_action_ask_\(name)" }
   }

   /// A way to combine creatures.
   public struct CombineMethod
   {
      public let name: String

      /// How many inputs it takes.
      public let inputs: ClosedRange<Int>

      /// Whether the player picks the result, and whether inputs may come out of the boxes.
      public let offers_results: Bool
      public let takes_from_boxes: Bool

      /// Per input whether it is an item rather than a creature.
      public let are_items: [Bool]

      public init(name: String, inputs: ClosedRange<Int>, offers_results: Bool, takes_from_boxes: Bool,
                  are_items: [Bool])
      {
         self.name = name
         self.inputs = inputs
         self.offers_results = offers_results
         self.takes_from_boxes = takes_from_boxes
         self.are_items = are_items
      }
   }

   /// Eggs, and the nurseries they come from.
   public struct Eggs
   {
      static let MEMBER = "egg_member"

      public var has_eggs = false
      public var nurseries: [String] = []
      public var hatch_script: String?

      public init() {}
   }

   /// Contacts and calls.
   public struct Calls
   {
      static let METHOD = "call_method"
      static let CONTACT = "call_contact"

      /// The events with scripts, in the engine's order.
      static let EVENTS = ["ring", "arrive", "lose"]

      public var lists: [String] = []

      /// The methods, and whether the contacts call the player with them.
      public var methods: [(name: String, is_incoming: Bool)] = []
      public var scripts: [String: String] = [:]

      public init() {}
   }

   /// The engine's own roles, with the numbers they keep. Without a battle manifest scripts know these.
   private static let ENGINE_ROLES =
      [("species_key", 0, 32, 1), ("seed", 1, 32, 1), ("owner_id", 2, 16, 1), ("experience", 4, 24, 1),
       ("level", 5, 8, 1), ("moves", 6, 16, 4), ("pp", 7, 7, 4), ("pp_ups", 8, 2, 4), ("stat_genes", 9, 5, 6),
       ("stat_training", 10, 8, 6), ("stat_awaken", 11, 8, 6), ("trait", 12, 5, 1), ("passive_selector", 13, 4, 1),
       ("held_item", 14, 16, 1), ("current_hp", 15, 16, 1), ("primary_status", 16, 8, 1), ("nickname", 20, 8, 12),
       ("text_language", 23, 8, 1)]
   private static let PARTY_SIZE = 6

   public var roles = ENGINE_ROLES.map { Role(name: $0, id: $1, width: $2, count: $3) }
   public var party_size = PARTY_SIZE

   /// Whether the roles come from the game's own record layout.
   public var has_layout = false

   /// The items' and shops' names, or nil without a battle manifest.
   public var items: [String]?
   public var shops: [String]?

   public var field_effects: [FieldEffect] = []
   public var step_effects: [StepEffect] = []
   public var field_actions: [FieldAction] = []
   public var combine_methods: [CombineMethod] = []
   public var eggs = Eggs()
   public var calls = Calls()

   /// The expressions of the combination methods, the nurseries and the calls: they may read flags and variables.
   public var expressions: [String] = []

   /// What scripts know without a battle manifest.
   public init() {}

   func role(_ name: String) -> Role? { roles.first { $0.name == name } }

   /// The flags and variables expressions read as "flag.NAME" and "var.NAME", by first appearance.
   static func references(in expressions: [String]) -> [ScriptName]
   {
      let is_part = { (character: Character) in
         character.isASCII && (character.isLetter || character.isNumber || character == "_")
      }
      var found: [ScriptName] = []

      for text in expressions
      {
         // Words and the points between them; "a.flag.x" reads no flag.
         for word in text.split(whereSeparator: { !is_part($0) && $0 != "." })
         {
            let parts = word.split(separator: ".", omittingEmptySubsequences: false)

            guard parts.count > 1, let kind = ScriptName.Kind(rawValue: String(parts[0])),
                  let first = parts[1].first, !first.isNumber else
            {
               continue
            }

            let name = ScriptName(kind, String(parts[1]))
            found += found.contains(name) ? [] : [name]
         }
      }

      return found
   }
}

/// A flag, variable, script or native by name.
public struct ScriptName: Hashable
{
   public enum Kind: String
   {
      case flag, variable = "var", script, native
   }

   public let kind: Kind
   public let name: String

   public init(_ kind: Kind, _ name: String)
   {
      self.kind = kind
      self.name = name
   }
}
