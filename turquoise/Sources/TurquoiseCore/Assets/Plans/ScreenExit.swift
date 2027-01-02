/// How a full-screen scene leaves: with its last fade or at once, and whether another one takes its place.
struct ScreenExit: Equatable
{
   /// A way to leave.
   struct Call
   {
      let name: String
      let label: String

      /// Whether another screen starts instead of what is below.
      let replaces: Bool

      /// Whether the last fade is left out; the screen has faded by itself.
      let is_now: Bool
   }

   static let CALLS = [Call(name: "close", label: "Fade out and close", replaces: false, is_now: false),
                       Call(name: "close_now", label: "Close at once", replaces: false, is_now: true),
                       Call(name: "replace", label: "Fade out, then another screen", replaces: true, is_now: false),
                       Call(name: "replace_now", label: "Another screen at once", replaces: true, is_now: true)]

   private static let KEY = "exit"
   private static let CALL = "call"
   private static let NEXT = "next"
   private static let KEYS = [CALL, NEXT]

   var call: String

   /// The name of the plan of the screen that takes its place; empty: none is named.
   var next: String

   var kind: Call { ScreenExit.CALLS.first { $0.name == call } ?? ScreenExit.CALLS[0] }

   /// What a plan says.
   init(_ plan: JsonObject)
   {
      let given = plan.child(ScreenExit.KEY)
      call = given?.text(ScreenExit.CALL) ?? ScreenExit.CALLS[0].name
      next = given?.text(ScreenExit.NEXT) ?? ""
   }

   static func is_given(_ plan: JsonObject) -> Bool { plan.has(KEY) }

   /// Refuses what a plan can't say, or this engine can't do.
   static func check(_ value: Json, _ rules: PlanRules) throws
   {
      guard let given = value.object, Set(given.keys).isSubset(of: KEYS) else
      {
         throw DocumentError("an exit is {\(KEYS.joined(separator: ", "))}")
      }

      let call = given.get(CALL, missing: .string(CALLS[0].name))

      guard let name = call.text, CALLS.contains(where: { $0.name == name }) else
      {
         let known = CALLS.map(\.name).joined(separator: ", ")
         throw DocumentError("exit call \(JsonText.repr(call)): one of \(known)")
      }

      guard rules.has_exit(name) else
      {
         throw DocumentError("the engine's screen.h has no \(name)() (it came with a newer engine)")
      }

      let next = given[NEXT]

      guard !next.is_truthy || next.text.map(PlanField.is_name) == true else
      {
         throw DocumentError("exit next \(JsonText.repr(next)): a plan's snake_case name")
      }
   }

   /// Checks what the plan says.
   static func check(_ plan: JsonObject, _ rules: PlanRules) throws { try check(plan[KEY], rules) }

   /// Sets how a plan's screen leaves. Closing with the fade is the usual way and isn't written.
   static func set(_ plan: Document, _ call: String, next: String = "", _ rules: PlanRules) throws
   {
      let replaces = CALLS.first { $0.name == call }?.replaces == true
      let made = JsonObject([(CALL, .string(call)), (NEXT, .string(replaces ? next : ""))])
      try check(.object(made), rules)

      if call == CALLS[0].name
      {
         plan.data.remove(KEY)
         return
      }

      if !made[NEXT].is_truthy
      {
         made.remove(NEXT)
      }

      plan.data[KEY] = .object(made)
   }

   /// What happens in which display frame, counted from the one the screen leaves in.
   static func frames(_ plan: JsonObject, _ rules: PlanRules) throws -> [(frame: Int, what: String)]
   {
      let exit = ScreenExit(plan)
      let next = exit.next.isEmpty ? "the next screen" : exit.next
      let then = exit.kind.replaces
         ? "\(next)'s setup makes its first call (what is below stays given up)"
         : "what is below resumes (a screen's setup again with resumed = true, or the field's Host::resume steps)"

      if exit.kind.is_now
      {
         return [(0, "\(exit.call)(): no out fade; the frame's other steps run, the screen leaves at its end"),
                 (1, then)]
      }

      let calls = try ScreenPlans.levels(plan, "out", rules).count
      let leaves = max(1, calls)
      var frames = [(0, calls > 0 ? "\(exit.call)(): the out fade's first call (\(calls) calls, one a frame)"
                                  : "\(exit.call)(): no out fade (out is none)")]

      if calls > 1
      {
         frames.append((calls - 1, "the out fade's last call"))
      }

      return frames + [(leaves, "the screen leaves (Screen::leave(false)); nothing else runs"), (leaves + 1, then)]
   }
}
