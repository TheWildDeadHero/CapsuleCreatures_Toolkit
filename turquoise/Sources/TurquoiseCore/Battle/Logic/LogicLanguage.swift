/// What the effect language offers, for the pickers and the colours of the logic editor.
public enum LogicLanguage
{
   /// A hook or a phase of a move that code can be at.
   public struct Hook
   {
      public let name: String

      /// The kinds of owners that may have it.
      public let owners: [String]

      /// Who the holder and the other are.
      public let binds: String
      public let value: ValueRange?
      public let results: [String]

      /// What the engine draws around it.
      public let draws: String

      /// Whether it may wait.
      public let yields: Bool

      /// Whether it is a phase of a move.
      public let phase: Bool

      /// Whether it may run for each foe.
      public let per_foe: Bool
   }

   /// The hooks and phases a battle's owners may have.
   public static func hooks(of kind: String? = nil) throws -> [Hook]
   {
      if let kind
      {
         try LogicOwners.check_kind(kind)
      }

      return EffectHooks.ALL.compactMap { hook in
         let is_global = LogicSources.GLOBAL_HOOKS.contains(hook.name)
         let owners = hook.owners.filter {
            LogicOwners.KINDS.contains($0) && (is_global || $0 != LogicOwners.GLOBAL_KIND)
         }.sorted()

         guard !owners.isEmpty, kind.map(owners.contains) != false else
         {
            return nil
         }

         return Hook(name: hook.name, owners: owners, binds: hook.binds, value: hook.value,
                     results: hook.results.sorted(), draws: hook.draws,
                     yields: EffectHooks.YIELD_PHASES.contains(hook.name),
                     phase: EffectHooks.MOVE_PHASES.contains(hook.name),
                     per_foe: EffectHooks.PER_FOE_HOOKS.contains(hook.name))
      }
   }

   /// A point of the ruleset that a handler can change.
   public struct Point
   {
      public let name: String
      public let id: Int
      public let holder: String
      public let sources: [String]
      public let range: Json
   }

   public static func points(_ project: BattleProject) throws -> [Point]
   {
      return try PipelineEdits.point_names(project).enumerated().map { index, name in
         let point = try PipelineEdits.point(project, name)
         return Point(name: name, id: index, holder: point.text("holder") ?? PipelineEdits.DEFAULT_HOLDER,
                      sources: point.array("sources")?.texts ?? [], range: point.array("range").map(Json.array) ?? [])
      }
   }

   // -- functions ----------------------------------------------------------------------------------------------------

   /// The names of a function's arguments, and what it gives.
   private static let FUNCTION_HELP: [String: (arguments: [String], text: String)] = [
      "min": (["a", "b"], "the smaller of a and b"),
      "max": (["a", "b"], "the larger of a and b"),
      "clamp": (["v", "lo", "hi"], "v kept within [lo, hi]"),
      "abs": (["v"], "v without its sign"),
      "pick": (["i", "a", "b", MORE], "the i-th of the values after it (from 0)"),
      "scale": (["v", "q8"], "v times q8 / 256"),
      "chance": (["n", "m"], "true n times in m (draws a random number unless certain)"),
      "between": (["lo", "hi"], "a random number from lo to hi"),
      "rand": (["n"], "a random number from 0 to n - 1"),
      "is_foe": (["a", "b"], "whether battler b is a foe of battler a"),
      "is_ally": (["a", "b"], "whether battler b is an ally of battler a"),
      "odds": (["n", "m", "by", "on"], "true n times in m as the ruleset's effect_odds pipeline scales them, by " +
                                       "battler `by` on battler `on` (default user on target; the pipeline reads " +
                                       "the odds stat of both); without the pipeline: the plain odds, as chance()"),
   ]

   private static let ODDS = "odds"
   private static let MORE = "..."

   /// A function for the picker.
   public struct Function
   {
      public let name: String

      /// The fewest and the most arguments.
      public let fewest: Int
      public let most: Int

      /// How it is called: `clamp(v, lo, hi)`.
      public let signature: String
      public let help: String
   }

   public static let FUNCTIONS: [Function] = EffectLanguage.FUNCTIONS.entries.sorted { $0.0 < $1.0 }.map
   { name, count in
      let (names, help) = FUNCTION_HELP[name] ?? ([], "")
      let known = names.filter { $0 != MORE }
      let shown = known.isEmpty ? (0..<count.lowerBound).map { "a\($0)" } : known
      let rest = shown.prefix(count.upperBound).dropFirst(count.lowerBound) + (names.contains(MORE) ? [MORE] : [])
      let optional = rest.isEmpty ? "" : "[, \(BattleChecks.listed(rest))]"
      let needed = BattleChecks.listed(shown.prefix(count.lowerBound))
      return Function(name: name, fewest: count.lowerBound, most: count.upperBound,
                      signature: "\(name)(\(needed)\(optional))", help: help)
   }

   /// A call to insert, with plain values for its arguments.
   /// - Parameter subjects: The battlers for odds(); nil takes the language's own.
   public static func call(_ name: String, count: Int, subjects: [String]? = nil) throws -> String
   {
      guard let counts = EffectLanguage.FUNCTIONS[name] else
      {
         throw DocumentError("unknown function \(JsonText.repr(name)) (functions: " +
                             "\(BattleChecks.listed(EffectLanguage.FUNCTIONS.keys.sorted())))")
      }

      var arguments = Array(repeating: "1", count: max(counts.lowerBound, min(counts.upperBound, count)))

      if name == ODDS
      {
         let own = subjects?.isEmpty == false ? subjects! : EffectLanguage.ODDS_DEFAULT_SUBJECTS
         let first = EffectLanguage.ODDS_FIRST_BATTLER

         for place in arguments.indices.dropFirst(first)
         {
            arguments[place] = own[(place - first) % own.count]
         }

         arguments[1] = "2"
      }

      return "\(name)(\(BattleChecks.listed(arguments)))"
   }

   // -- references and words -----------------------------------------------------------------------------------------

   /// What code can read, by what it is read of.
   public static let REFERENCES: OrderedMap<String, EffectReferences.Table> = OrderedMap([
      ("battler", EffectReferences.BATTLER), ("move", EffectReferences.MOVE), ("field", EffectReferences.FIELD),
      ("side", EffectReferences.SIDE), ("global", EffectReferences.GLOBAL)])

   /// The words of the language by class, for colours and completion.
   public static let WORDS: OrderedMap<String, [String]> = {
      let flags = EffectPrimitives.ALL.values.joined().flatMap { parameter -> [String] in
         guard case .flags(let words) = parameter else
         {
            return []
         }

         return words
      }
      let modes = EffectLanguage.MODIFY_MODES + EffectLanguage.SWITCH_MODES + EffectLanguage.BATTLER_SETS +
                  EffectLanguage.ASK_KINDS + flags + [EffectHooks.PER_FOE_WORD, "true", "false", "announce", "at",
                                                      "about", "value", "heal"]

      return OrderedMap([
         ("keywords", EffectLanguage.STATEMENT_WORDS.union(["else"]).sorted()),
         ("primitives", EffectPrimitives.ALL.keys.sorted()), ("owners", EffectLanguage.OWNER_KINDS.keys.sorted()),
         ("hooks", EffectHooks.ALL.map(\.name)), ("functions", EffectLanguage.FUNCTIONS.keys.sorted()),
         ("context", EffectLanguage.CONTEXT_WORDS.union([EffectLanguage.NONE_WORD]).sorted()),
         ("modes", Set(modes).sorted())])
   }()

   /// The battlers code names.
   public static let BATTLER_SUBJECTS = EffectLanguage.BATTLER_SUBJECTS
}
