/// The effect code a condition's fields stand for (the templates of the engine's tools/battlec/conditions.py).
enum ConditionTemplates
{
   private typealias Ratio = BattleValues.Ratio

   private static let INDENT = "   "

   /// Bits a share of the hit points is scaled by.
   private static let SHARE_SHIFT = 8

   /// A name as effect code writes it.
   static func quoted(_ name: String) -> String { PlainJson.format(.string(name)) }

   /// An owner's block of handlers, or nothing without any.
   private static func block(_ kind: String, _ name: String, _ handlers: [String]) -> String
   {
      guard !handlers.isEmpty else
      {
         return ""
      }

      let body = handlers.map { INDENT + $0 }.joined(separator: "\n")
      return "\(kind) \(quoted(name)) {\n\(body)\n}\n"
   }

   /// A chain of conditions; the one without a condition ends it.
   private static func branches(_ parts: [(condition: String?, body: String)]) -> String
   {
      var made: [String] = []

      for (index, part) in parts.enumerated()
      {
         guard let condition = part.condition else
         {
            made.append(index == 0 ? part.body : "else { \(part.body) }")
            break
         }

         made.append("\(index == 0 ? "if" : "else if") \(condition) { \(part.body) }")
      }

      return made.joined(separator: " ")
   }

   private static func type_test(_ types: [String]) -> String
   {
      return types.map { "holder.has_type(\(quoted($0)))" }.joined(separator: " or ")
   }

   /// A condition that is met by chance, or nil when it always is.
   private static func odds_test(_ odds: Ratio) -> String?
   {
      return odds.n >= odds.d ? nil : "chance(\(odds.n), \(odds.d))"
   }

   // -- statuses and weathers ----------------------------------------------------------------------------------------

   /// A status's code.
   static func status(_ status: BattleConditions.Status) -> String
   {
      let template = status.template
      var handlers: [String] = []

      if !template.immune.isEmpty
      {
         handlers.append("on try_start when \(type_test(template.immune)) { immune; }")
      }

      if template.turns.hi > 0
      {
         handlers.append("on start { holder.status_counter = between(\(template.turns.lo), \(template.turns.hi)); }")
      }

      let parts = before_move(template)

      if !parts.isEmpty
      {
         handlers.append("on before_move { \(branches(parts)) }")
      }

      if let type = template.thaw_type
      {
         handlers.append("on damaging_hit when move.type == \(quoted(type)) { cure holder; }")
      }

      if template.residual > 0
      {
         let grows = template.escalation_cap > 0
         let grow = grows ? "holder.status_aux = min(holder.status_aux + 1, \(template.escalation_cap)); " : ""
         let share = "holder.max_hp * \(template.residual)" + (grows ? " * holder.status_aux" : "")
         handlers.append("on residual { \(grow)text residual; damage_hp holder max(1, \(share) >> \(SHARE_SHIFT)); }")
      }

      let leave = (template.escalation_cap > 0 ? ["holder.status_aux = 0;"] : []) +
                  (template.cured_on_switch ? ["cure holder quiet;"] : [])

      if !leave.isEmpty
      {
         handlers.append("on switch_out { \(leave.joined(separator: " ")) }")
      }

      return block("status", status.source_name, handlers)
   }

   private static func before_move(_ template: BattleConditions.Status.Template) -> [(condition: String?, body: String)]
   {
      var parts: [(condition: String?, body: String)] = []

      if let flag = template.thaw_flag
      {
         parts.append(("move.has(\(quoted(flag)))", "cure holder;"))
      }

      guard template.turns.hi == 0 else
      {
         return parts + [(nil, "if holder.status_counter > 0 { holder.status_counter -= 1; } " +
                               "if holder.status_counter == 0 { cure holder; } else { text skip; stop; }")]
      }

      for (odds, body) in [(template.cure, "cure holder;"), (template.skip, "text skip; stop;")] where odds.n > 0
      {
         parts.append((odds_test(odds), body))

         if odds.n >= odds.d
         {
            // It always happens, so what follows never does.
            break
         }
      }

      return parts
   }

   /// A weather's code.
   static func weather(_ weather: BattleConditions.Weather) -> String
   {
      let template = weather.template

      guard template.residual > 0 else
      {
         return ""
      }

      let when = template.immune.isEmpty ? "" : " when not (\(type_test(template.immune)))"
      return block("weather", weather.source_name,
                   ["on field_residual\(when) { text hurts; damage_hp holder max(1, holder.max_hp * " +
                    "\(template.residual) >> \(SHARE_SHIFT)); }"])
   }

   // -- the other conditions -----------------------------------------------------------------------------------------

   /// The statement that shows a condition's text, or nil when it has none.
   private static func show(_ texts: OrderedMap<String, BattleConditions.Text>, _ slot: String) -> String?
   {
      switch texts[slot]
      {
         case .none:
            return nil

         case .text:
            return "text \(quoted(slot));"

         case .message(let name):
            return "say \(quoted(name)) at holder;"
      }
   }

   /// A volatile condition's code.
   static func volatile(_ volatile: BattleConditions.Volatile) -> String
   {
      let template = volatile.template
      let name = quoted(volatile.source_name)
      let counter = "holder.counter(\(name))"
      var handlers: [String] = []
      var start: [String] = []

      if let chain = template.chain
      {
         let odds = (1...chain.cap).map { step in String((0..<step).reduce(1) { found, _ in found * chain.den }) }
         let roll = "let n = \(counter); if n > 0 and not chance(1, pick(n - 1, \(odds.joined(separator: ", ")))) " +
                    "{ \(counter) = 0; fail; } \(counter) = min(n + 1, \(chain.cap));"
         handlers += ["on try_start { \(roll) }", "on already { \(roll) }"]

         if let flag = chain.kept_by
         {
            handlers.append("on before_move when not move.has(\(quoted(flag))) { \(counter) = 0; }")
         }
      }

      if let rolled = template.rolled
      {
         start.append("if value > 0 { \(counter) = value; } else { \(counter) = between(\(rolled.lo), \(rolled.hi)); }")
      }

      start += show(volatile.texts, "start").map { [$0] } ?? []

      if !start.isEmpty
      {
         handlers.append("on start { \(start.joined(separator: " ")) }")
      }

      for slot in ["already", "end"]
      {
         handlers += show(volatile.texts, slot).map { ["on \(slot) { \($0) }"] } ?? []
      }

      if template.rolled != nil
      {
         let hook = template.counts == BattleConditions.COUNTS[0] ? "before_move" : "residual"
         handlers.append("on \(hook) { if \(counter) == 0 { vol_off holder \(name); } else { \(counter) -= 1; } }")
      }

      if let skip = template.skip
      {
         let tests = (template.rolled == nil ? [] : ["holder.has(\(name))"]) + (odds_test(skip).map { [$0] } ?? [])
         let when = tests.isEmpty ? "" : " when " + tests.joined(separator: " and ")
         handlers.append("on before_move\(when) { \(show(volatile.texts, "skip") ?? "") stop; }")
      }

      return block("volatile", volatile.source_name, handlers)
   }

   /// The code of a side or field condition, which only shows its texts.
   static func condition(_ kind: String, _ condition: BattleConditions.Condition) -> String
   {
      return block(kind, condition.source_name, BattleConditions.CONDITION_TEXT_SLOTS.compactMap { slot in
         show(condition.texts, slot).map { "on \(slot) { \($0) }" }
      })
   }
}
