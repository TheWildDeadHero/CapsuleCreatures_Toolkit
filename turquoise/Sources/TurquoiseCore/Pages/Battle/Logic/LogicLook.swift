import Foundation

/// The colors of effect code, the words it is completed with and the help of a word.
struct LogicLook
{
   private static let NO_VALUE = "-"

   /// Comments, texts, numbers and words.
   private static let PARTS = Pattern(##"(#[^\n]*)|("(?:[^"\\\n]|\\.)*")|"## +
                                      #"(\b(?:[0-9]+\.[0-9]+|0[xX][0-9A-Fa-f]+|[0-9]+)\b)|([A-Za-z_][A-Za-z0-9_]*)"#)

   /// What each group of the pattern is; a word's color depends on the word.
   private static let KINDS: [CodeField.SpanKind?] = [.comment, .text, .number, nil]

   /// What the classes of words look like; a word of two classes has the later one's color.
   private static let CLASSES: [(name: String, kind: CodeField.SpanKind)] = [
      ("context", .reference), ("hooks", .reference), ("primitives", .type), ("functions", .type),
      ("keywords", .keyword), ("modes", .keyword), ("owners", .keyword),
   ]

   private static let WORD_KINDS: [String: CodeField.SpanKind] = {
      let pairs = CLASSES.flatMap { look in (LogicLanguage.WORDS[look.name] ?? []).map { ($0, look.kind) } }
      return Dictionary(pairs) { _, last in last }
   }()

   private static let OPERATORS = ["and", "or", "not", "true", "false"]

   /// The groups of reads that need no battler before them.
   private static let PLAIN_GROUPS = ["move", "field"]

   /// What an expression is completed with: the words of the language and the battle's names.
   let expression_words: [String]

   /// What a source is completed with.
   let source_words: [String]

   private let points: [LogicLanguage.Point]

   init(_ project: BattleProject)
   {
      let words = LogicLanguage.WORDS
      let battler_reads = LogicLanguage.BATTLER_SUBJECTS.flatMap { subject in
         (LogicLanguage.REFERENCES["battler"]?.keys ?? []).map { "\(subject).\($0)" }
      }
      let plain_reads = LogicLook.PLAIN_GROUPS.flatMap { group in
         (LogicLanguage.REFERENCES[group]?.keys ?? []).map { "\(group).\($0)" }
      }
      let names = LogicNames.lists(project).values.joined().filter(LogicLook.is_word)
      var expressions = Set(LogicLook.OPERATORS + battler_reads + plain_reads)

      for more in [words["context"] ?? [], words["functions"] ?? [], Array(names)]
      {
         expressions.formUnion(more)
      }

      expression_words = expressions.sorted()
      source_words = expressions.union(words.values.joined()).sorted()
      points = (try? LogicLanguage.points(project)) ?? []
   }

   private static func is_word(_ name: String) -> Bool
   {
      let is_letter = { (mark: Unicode.Scalar) in mark == "_" || mark.isASCII && mark.properties.isAlphabetic }
      let is_part = { (mark: Unicode.Scalar) in is_letter(mark) || ("0"..."9").contains(mark) }
      return name.unicodeScalars.first.map(is_letter) == true && name.unicodeScalars.allSatisfy(is_part)
   }

   // -- colors -------------------------------------------------------------------------------------------------------

   /// The stretches of effect code to color, in order. Places count UTF-16 units.
   static func spans(_ source: String) -> [CodeField.Span]
   {
      return PARTS.all(in: source).compactMap { match in
         let group = KINDS.indices.first { match[$0 + 1] != nil } ?? 0
         let kind = KINDS[group] ?? WORD_KINDS[match.text(0)]
         return kind.map { CodeField.Span(match.span.lowerBound, match.span.count, $0) }
      }
   }

   // -- help ---------------------------------------------------------------------------------------------------------

   /// What the engine's catalog says about a hook or a phase.
   static func text(of hook: LogicLanguage.Hook) -> String
   {
      let value = hook.value.map { "value: \($0.lo)..\($0.hi)" } ?? "value: \(NO_VALUE) (no modify)"
      let lines = [hook.binds, value, "verdicts: \(listed(hook.results))",
                   "engine draws: \(hook.draws.isEmpty ? "none" : hook.draws)",
                   "may yield / ask: \(hook.yields ? "yes" : "no")"]
      return (lines + (hook.per_foe ? ["per_foe: runs once per foe"] : []) + ["held by: \(listed(hook.owners))"])
         .joined(separator: "\n")
   }

   /// What the ruleset says about a point.
   static func text(of point: LogicLanguage.Point) -> String
   {
      let ends = point.range.array?.items ?? []
      return ["point \(point.id): modifies the ruleset value, pure code", "holder: \(point.holder)",
              "sources: \(listed(point.sources))",
              "range: " + (ends.count > 1 ? "\(ends[0].words)..\(ends[1].words)" : NO_VALUE),
              "draws: none (pure)", "may yield / ask: no"].joined(separator: "\n")
   }

   private static func listed(_ words: [String]) -> String
   {
      return words.isEmpty ? NO_VALUE : words.joined(separator: ", ")
   }

   /// The help of a word of effect code, or nil.
   /// - Parameter before: the code before it; after a dot the word is something read.
   func help(_ word: String, after before: String) -> String?
   {
      if before.hasSuffix(".")
      {
         let found = LogicLanguage.REFERENCES.values.compactMap { $0[word] }.first
         return found.map { "\(word)\($0.arg.map { "(\($0))" } ?? ""): gives \($0.kind)" }
      }

      if let function = LogicLanguage.FUNCTIONS.first(where: { $0.name == word })
      {
         return "\(function.signature): \(function.help)"
      }

      if let hook = (try? LogicLanguage.hooks())?.first(where: { $0.name == word })
      {
         return LogicLook.text(of: hook)
      }

      return points.first { $0.name == word }.map(LogicLook.text(of:))
   }
}
