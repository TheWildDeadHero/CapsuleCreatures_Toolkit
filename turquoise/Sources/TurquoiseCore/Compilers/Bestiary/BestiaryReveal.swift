/// Which parameters and functions an entry shows, and when.
struct BestiaryReveal
{
   private typealias Condition = CompiledBestiary.Condition

   private let file: String
   private let parameters: [BestiaryParameter]
   private let functions: [CompiledBestiary.Function]
   private let parameter_places: [String: Int]

   /// What rules may show: every parameter, and every function but the reveal one.
   private let subjects: [(name: String, subject: Int)]

   private init(_ compiled: CompiledBestiary)
   {
      (file, parameters, functions) = (compiled.file, compiled.parameters, compiled.functions)
      let own = compiled.parameters.enumerated().map { (name: $1.name, subject: $0) }
      parameter_places = Dictionary(uniqueKeysWithValues: own.map { ($0.name, $0.subject) })
      subjects = own + compiled.functions.enumerated().filter { $1.kind != .reveal }.map {
         ($1.name, BestiaryFormat.FUNCTION_SUBJECT + $0)
      }
   }

   static func compile(_ function: CompiledBestiary.Function,
                       _ compiled: CompiledBestiary) throws -> [CompiledBestiary.RevealRule]
   {
      let reader = BestiaryReveal(compiled)
      let where_ = "\(compiled.file): function \(JsonText.repr(function.name)) rules"

      guard let listed = function.source.array("rules") else
      {
         throw ManifestError("\(where_): a list of {\"params\": [names], \"when\": ...}")
      }

      let rules = try listed.items.enumerated().map { try reader.rule($1, "\(where_)[\($0)]") }
      let records = rules.reduce(0) { $0 + $1.subjects.count }
      let conditions = rules.reduce(0) { $0 + $1.subjects.count * $1.when.count }

      guard max(records, conditions) <= BestiaryFormat.MAX_RECORDS else
      {
         throw ManifestError("\(where_): too many rules (at most \(BestiaryFormat.MAX_RECORDS) rule records and " +
                             "conditions)")
      }

      return rules
   }

   private func rule(_ value: Json, _ where_: String) throws -> CompiledBestiary.RevealRule
   {
      let given = try BestiaryFormat.check_keys(value, BestiaryFormat.RULE_KEYS, where_)

      guard let names = given.array("params"), names.count > 0, names.texts.count == names.count,
            Set(names.texts).count == names.count else
      {
         throw ManifestError("\(where_): params lists the parameters and functions it shows, each once")
      }

      let shown = try names.texts.map { name -> Int in
         guard let found = subjects.first(where: { $0.name == name }) else
         {
            let known = subjects.isEmpty ? "the manifest declares none"
                                         : subjects.map(\.name).joined(separator: ", ")
            throw ManifestError("\(where_): unknown parameter or function \(JsonText.repr(name)) (\(known))")
         }

         return found.subject
      }

      let when = given["when"]

      guard !when.is_null else
      {
         throw ManifestError("\(where_): needs a when: \"seen\", \"caught\", {\"param\": counter, \"at_least\": N} " +
                             "or a list of them (all must hold)")
      }

      let conditions = when.array?.items ?? [when]

      guard (1...BestiaryFormat.MAX_CONDITIONS).contains(conditions.count) else
      {
         throw ManifestError("\(where_): when lists 1 to \(BestiaryFormat.MAX_CONDITIONS) conditions")
      }

      return CompiledBestiary.RevealRule(names: names.texts, subjects: shown,
                                         when: try conditions.enumerated().map {
                                            try condition($1, "\(where_) when[\($0)]")
                                         })
   }

   private func condition(_ value: Json, _ where_: String) throws -> Condition
   {
      if value.text == BestiaryFormat.SEEN
      {
         return .seen
      }

      if value.text == BestiaryFormat.CAUGHT
      {
         return .caught
      }

      guard let given = value.object else
      {
         throw ManifestError("\(where_): \"seen\", \"caught\", {\"param\": counter, \"at_least\": N} or " +
                             "{\"research_level\": N}, got \(JsonText.repr(value))")
      }

      if given.has(BestiaryFormat.RESEARCH_LEVEL)
      {
         return try research_level(given, where_)
      }

      try BestiaryFormat.check_keys(value, BestiaryFormat.AT_LEAST_KEYS, where_)
      let place = try BestiaryFormat.look_up(given["param"], parameter_places, file)

      guard let place, parameters[place].is_saved, parameters[place].kind == .number else
      {
         let counters = parameters.filter { $0.is_saved && $0.kind == .number }.map(\.name).joined(separator: ", ")
         throw ManifestError("\(where_): param names a save number parameter (a counter: " +
                             "\(counters.isEmpty ? "the manifest declares none" : counters)), got " +
                             JsonText.repr(given["param"]))
      }

      return .at_least(place, try BestiaryFormat.integer(given["at_least"], BestiaryFormat.LOWEST_NUMBER,
                                                         BestiaryFormat.HIGHEST_NUMBER, "\(where_) at_least"))
   }

   private func research_level(_ given: JsonObject, _ where_: String) throws -> Condition
   {
      try BestiaryFormat.check_keys(.object(given), BestiaryFormat.RESEARCH_LEVEL_KEYS, where_)

      guard let research = functions.first(where: { $0.kind == .research })?.name else
      {
         throw ManifestError("\(where_): research_level asks the research function's level, but the manifest " +
                             "declares no research function")
      }

      let named = given.get("research", missing: .string(research))

      guard named.text == research else
      {
         throw ManifestError("\(where_): research names the research function (\(JsonText.repr(research))), got " +
                             JsonText.repr(named))
      }

      return .research_level(try BestiaryFormat.integer(given[BestiaryFormat.RESEARCH_LEVEL], 0,
                                                        BestiaryFormat.MAX_LEVELS, "\(where_) research_level"))
   }
}

/// What play knows of an entry.
struct EntryProgress
{
   var is_seen = false
   var is_caught = false

   /// Its save parameters' values, by their indices; those left out are 0.
   var counters: [Int: Int] = [:]
   var research_level = 0
}

extension CompiledBestiary
{
   /// Whether an entry shows something: what no rule names is always shown, anything else when all conditions of one of
   /// its rules hold.
   func shows(_ subject: Int, _ progress: EntryProgress) -> Bool
   {
      let rules = (reveal ?? []).filter { $0.subjects.contains(subject) }
      return rules.isEmpty || rules.contains { $0.when.allSatisfy { holds($0, progress) } }
   }

   private func holds(_ condition: Condition, _ progress: EntryProgress) -> Bool
   {
      switch condition
      {
         case .seen:
            return progress.is_seen || progress.is_caught

         case .caught:
            return progress.is_caught

         case .at_least(let parameter, let least):
            return progress.counters[parameter] ?? 0 >= least

         case .research_level(let least):
            return progress.research_level >= least
      }
   }
}
