/// Edits a move route as text, one step per line, and checks it while it is typed. What is typed is kept here until it
/// is applied.
final class RouteBox
{
   private static let HEIGHT = 110.0
   private static let REMARK = "#"

   private let key: String
   private let refresh: () -> Void

   /// What the box shows the route of, and that route as it is stored: another one replaces what was typed.
   private var place = ""
   private var stored: Json = .null

   private var text = ""
   private var repeats = true
   private var skips = false

   /// - Parameters:
   ///   - key: the text's key in the panel.
   ///   - refresh: shows the panel again.
   init(_ key: String, refresh: @escaping () -> Void)
   {
      self.key = key
      self.refresh = refresh
   }

   /// The box for a route.
   /// - Parameters:
   ///   - place: whose route it is.
   ///   - flags: the flags its steps may name, or nil when those aren't known.
   ///   - apply: stores the steps, and whether they repeat and skip blocked ones.
   func view(_ route: Json, of place: String, flags: [String]?,
             apply: @escaping (_ steps: [String], _ repeats: Bool, _ skips: Bool) -> Void) -> Node
   {
      if place != self.place || route != stored
      {
         (self.place, stored) = (place, route.copy())
         text = route.object?.texts("steps").joined(separator: "\n") ?? ""
         repeats = route.object?.get("repeat", missing: true) != false
         skips = route.object?["skip"] == true
      }

      let problem = ObjectEdits.route_error(ObjectEdits.steps(text), repeats: repeats, skips: skips, flags: flags.map(Set.init))

      var code = CodeField(text: text, color: RouteBox.colors) { [weak self] in
         self?.text = $0
         self?.refresh()
      }

      code.placeholder = "One step per line, such as:\nleft 2\nwait 30\nright 2"
      code.complete = { RouteBox.next_words($0, flags ?? []) }
      code.help = { word, _ in RouteWords.step(word)?.help }

      return .column(
         Node(.code(code)).with(key: key, height: RouteBox.HEIGHT),
         .row(.check("Repeat", repeats) { [weak self] in
            self?.repeats = $0
            self?.refresh()
         },
         .check("Skip blocked steps", skips) { [weak self] in
            self?.skips = $0
            self?.refresh()
         },
         .button("Apply route") { [weak self] in
            if let self
            {
               apply(ObjectEdits.steps(text), repeats, skips)
            }
         }.with(key: "apply \(key)", enabled: problem == nil)),
         .label(problem ?? "The steps compile.", problem == nil ? .muted : .error))
   }

   /// The words that may come next: a step at the start of a line, else what the step takes.
   private static func next_words(_ before: String, _ flags: [String]) -> [String]
   {
      let line = before.split(separator: "\n", omittingEmptySubsequences: false).last ?? ""
      let words = line.split(whereSeparator: \.isWhitespace).map(String.init)

      guard let step = words.first, words.count > 1 || line.last?.isWhitespace == true else
      {
         return RouteWords.WORDS
      }

      return ["set", "clear"].contains(step) ? flags : RouteWords.step(step)?.arguments ?? []
   }

   /// Colors the step words and the remarks.
   private static func colors(_ text: String) -> [CodeField.Span]
   {
      var start = 0
      var spans: [CodeField.Span] = []

      for line in text.split(separator: "\n", omittingEmptySubsequences: false)
      {
         let indent = line.prefix(while: \.isWhitespace).utf16.count
         let words = line.dropFirst(line.prefix(while: \.isWhitespace).count)
         let word = words.prefix { !$0.isWhitespace }

         if words.hasPrefix(REMARK)
         {
            spans.append(.init(start + indent, words.utf16.count, .comment))
         }
         else if RouteWords.step(String(word)) != nil
         {
            spans.append(.init(start + indent, word.utf16.count, .keyword))
         }

         start += line.utf16.count + 1
      }

      return spans
   }
}
