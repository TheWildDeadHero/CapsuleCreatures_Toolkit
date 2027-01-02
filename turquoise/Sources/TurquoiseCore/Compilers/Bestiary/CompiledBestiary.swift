/// A compiled bestiary: what the Bestiary page shows, and what the engine gets.
public struct CompiledBestiary
{
   public struct Entry: Equatable
   {
      public let key: String

      /// Its species as the manifest names it, or nil.
      public let species: String?
   }

   public struct Area: Equatable
   {
      public let name: String
      public let maps: [String]
   }

   /// A numbering of the entries.
   public struct Dex: Equatable
   {
      public let name: String

      /// The entries' numbers in its order; nil: every entry in order.
      public internal(set) var entries: [Int]?

      /// Whether its entries follow from the habitat under its level.
      let is_from_habitat: Bool

      /// The level of the worlds tree it is for, or nil.
      let scope: Scope?
   }

   /// A level of the worlds tree a dex names.
   struct Scope: Equatable
   {
      let kind: TreeLevel.Kind
      let name: String
   }

   /// A result the engine computes for every entry.
   public struct Function
   {
      let name: String
      let kind: BestiaryFormat.FunctionKind

      /// A habitat's spawn-rarity tiers, the most common first.
      var tiers: [Tier] = []

      /// Its manifest entry: the rules, tasks and levels in it are checked once the parameters are known.
      let source: JsonObject
   }

   /// A spawn-rarity tier.
   struct Tier
   {
      let name: String

      /// The least share of a table it needs.
      let least: Fraction
   }

   /// A parameter's value of an entry.
   public enum Value: Equatable
   {
      case number(Int)

      /// A text's codes with their end.
      case codes([Int])
      case list([Int])
   }

   /// Where an entry appears in an area.
   public struct HabitatRecord: Equatable
   {
      public let area: Int

      /// A bit per encounter method it appears by; 0 for an area an override adds.
      public let methods: Int

      /// A bit per condition every one of its appearances there requires.
      public let conditions: Int

      /// Per method, in order, the best share of a table.
      public var shares: [Fraction] = []

      /// Per method, in order, the tier its share falls in; empty without tiers.
      public var tiers: [Int] = []
   }

   /// A change of an entry's computed habitat.
   struct Override: Equatable
   {
      let add: [Int]
      let remove: [Int]
      let is_hidden: Bool
   }

   public struct Habitat
   {
      /// Per entry, the areas its species has encounter tables in.
      public var computed: [[HabitatRecord]] = []

      /// Per entry, the areas after its override.
      public var records: [[HabitatRecord]] = []

      /// Per entry, whether its habitat is hidden.
      public var is_hidden: [Bool] = []
      var overrides: [Override?] = []
      public let methods: [String]
      public let conditions: [String]
      public let tier_names: [String]
   }

   /// What an entry has to have before a rule shows something.
   enum Condition: Equatable
   {
      case seen
      case caught

      /// A save parameter, by its index, has at least a value.
      case at_least(Int, Int)
      case research_level(Int)
   }

   struct RevealRule
   {
      let names: [String]

      /// What it shows: a parameter's index, or `FUNCTION_SUBJECT` and a function's.
      let subjects: [Int]

      /// All of them have to hold.
      let when: [Condition]
   }

   struct Task
   {
      let name: String

      /// Its place in `TASK_EVENTS`.
      let event: Int
      let move: Int?
      let move_name: String?

      /// The save parameter it counts in, by its index.
      let counter: Int
      let counter_name: String

      /// The counter's least values, rising, with the points each gives.
      let steps: [(least: Int, points: Int)]

      /// The entries it is for, from 0 on; nil: every entry.
      let entries: [Int]?
   }

   struct Research
   {
      let tasks: [Task]

      /// The points each level needs, rising.
      let levels: [Int]
   }

   struct HeldItem: Equatable
   {
      let item: String

      /// Its outcomes of the draw.
      let share: Int
      let chance: Fraction
   }

   struct HeldItems
   {
      /// The draw's outcomes.
      let out_of: Int

      /// Per entry, what it may hold.
      let records: [[HeldItem]]
   }

   /// Where an area sits in the worlds tree.
   public struct Place: Equatable
   {
      /// The nearest level that holds all its maps, as messages name it.
      public let label: String

      /// The indices of that level and of those above it, by kind.
      public let levels: [TreeLevel.Kind: Int]
   }

   public struct Places
   {
      /// Per area; nil: it has no maps in the tree.
      public let areas: [Place?]

      /// Per dex, the index of the level it is for.
      let dexes: [Int?]

      /// The tree's names by kind.
      public let names: [TreeLevel.Kind: [String]]
   }

   /// The manifest's file name.
   public let file: String
   public internal(set) var entries: [Entry] = []
   public internal(set) var dexes: [Dex] = []
   public internal(set) var parameters: [BestiaryParameter] = []
   public internal(set) var areas: [Area] = []
   public internal(set) var functions: [Function] = []

   /// Per entry, its species' number or `NO_VALUE`.
   public internal(set) var species: [Int] = []

   /// Per parameter, each entry's value.
   public internal(set) var values: [[Value]] = []
   public internal(set) var habitat: Habitat?
   var reveal: [RevealRule]?
   var held_items: HeldItems?
   var research: Research?

   /// What is odd but builds.
   public internal(set) var warnings: [String] = []

   /// The battle data's species, by number.
   public internal(set) var species_names: [String] = []

   /// Nil without a worlds tree.
   public internal(set) var places: Places?

   /// Memory the save parameters take.
   public var save_bytes: Int { parameters.filter(\.is_saved).reduce(0) { $0 + $1.bytes } * entries.count }

   func function(_ kind: BestiaryFormat.FunctionKind) -> Function? { functions.first { $0.kind == kind } }
}
