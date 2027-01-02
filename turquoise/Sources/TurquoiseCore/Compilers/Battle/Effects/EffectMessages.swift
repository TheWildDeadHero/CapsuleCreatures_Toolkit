/// A problem of effect code, with a code that stays the same whatever its words are.
public struct EffectDiagnostic: Equatable
{
   public let code: String
   public let is_error: Bool
   public let reason: String
   public let file: String
   public let line: Int
   public let column: Int

   /// "error" or "warning".
   public var severity: String { is_error ? "error" : "warning" }

   /// The problem with its place.
   public var message: String { "\(ScriptError.place(file, line, column)): \(severity): \(reason)" }
}

/// The messages of the effect compiler (the engine's tools/effect_compiler.py, MESSAGES).
public enum EffectMessages
{
   /// Each problem's words; {name} stands for a field and {name!r} for a field in quotes.
   static let ALL: [String: String] = [
      "syntax": "{text}",
      "duplicate-owner": "{kind} {name!r} has logic twice",
      "unknown-owner": "unknown {kind} {name!r} (not in the structure's {list})",
      "duplicate-sub": "sub {name!r} is defined twice",
      "unknown-hook": "unknown hook {name!r}",
      "hook-owner": "a {kind} cannot have `on {hook}`",
      "move-hook": "moves use phases ({phases}), not `on {hook}`",
      "phase-owner": "only moves have phases (`{phase}`); write `on {phase}`",
      "unknown-point": "unknown point {name!r}",
      "unknown-sub": "unknown sub {name!r}",
      "recursion": "recursion: {cycle} (subs may not call themselves)",
      "call-depth": "sub calls nest {depth} deep (at most {limit})",
      "unknown-name": "unknown name {name!r}",
      "ambiguous-name": "{name!r} is ambiguous ({kinds}); compare it with a value of the kind meant",
      "unknown-id": "unknown {what} {name!r}",
      "no-list": "the structure declares no {list} (needed for {name!r})",
      "id-range": "{what} {name!r} has id {id}, above {limit}",
      "unknown-ref": "unknown reference {ref!r}",
      "ref-arg": "{ref!r} {need}",
      "unknown-subject": "unknown subject {name!r}",
      "not-writable": "{ref!r} cannot be written (writable: counters, words, status_counter, status_aux, roles)",
      "unknown-function": "unknown function {name!r}",
      "arity": "{name}() takes {want} argument(s), got {got}",
      "redeclared": "{name!r} is already declared here",
      "reserved": "{name!r} is a reserved word",
      "undeclared": "assignment to {name!r}, which is not declared (use let)",
      "too-many-locals": "{label}: needs {count} locals (at most {limit})",
      "stack-depth": "{label}: needs {count} operand stack slots (at most {limit})",
      "repeat-bound": "repeat max must be 1-{limit}, got {value}",
      "yield-context": "{what} only in a top-level phase (a move's use / hit / after_move, a condition's residual)",
      "damage-context": "damage only in a move's hit or land phase",
      "target-context": "set_target only in a move's target phase",
      "no-value": "modify needs a hook with a value ({hook} has none)",
      "per-foe": "per_foe is a switch_in or try_switch handler's mark (not {hook}'s)",
      "none-kind": "none stands for no {kinds}: compare it with one (or give it where one is expected)",
      "unstored-role": "role {name!r} is not stored (\"stored\": false: computed on read); it cannot be written",
      "no-result": "{what} is not a verdict of {hook}",
      "pure": "point handlers are pure: {what} is not allowed",
      "pure-hook": "{hook} handlers are pure (the AI runs them to score moves): {what} is not allowed",
      "absorb-context": "absorb only in a before_damage handler (a decoy taking the hit)",
      "recruit-context": "recruit only in an item's use_battle handler (the battle's Item action)",
      "keep-context": "keep_item only in an item's use_battle handler (the battle's Item action)",
      "rate-range": "recruit's rate is {lo} to {hi} (recruit_odds' rate_bonus input), got {value}",
      "encounter-context": "{what} only in an encounter or encounter_made handler (an encounter roll out of battle)",
      "steps-context": "field.step_effect only in a steps handler (a step effect's run out of battle)",
      "combine-context": "{what} only in a combine handler (a combination out of battle)",
      "unknown-input": "unknown input {name!r} (input.N with N below {limit}, or a slot role of the methods: {roles})",
      "unknown-item-slot": "unknown item slot {name!r} (one of the methods' item slots, or METHOD.ROLE: {roles})",
      "inherit-role": "{what}: role {name!r} cannot be inherited ({why})",
      "reroll-context": "encounter_reroll only in an encounter_made handler (after the pick)",
      "encounter-target": "on encounter has no creature yet: target is the holder itself, so {ref} is not " +
         "written there (write it in on encounter_made, or through holder on purpose)",
      "encounter-arg": "{what}'s {which} can reach {lo}..{hi}; it takes {min}..{max}",
      "field-effect-amount": "field_effect start: the amount is {amount}; it is 1 to {max}",
      "point-subject": "point handlers read holder, other, user or target only (not {name!r})",
      "hook-budget": "{label}: worst case {count} events (a hook program allows {limit})",
      "step-budget": "{label}: a segment between yields can emit {count} events (at most {limit} per step)",
      "too-many-types": "set_types takes 1-{limit} types",
      "too-many-tags": "an owner gives at most {limit} tags",
      "unreachable": "unreachable statement",
      "saturation": "{what} can reach [{lo}, {hi}] and saturate at the int32 limits",
      "odds-range": "odds() operand {which} can reach {hi}; the engine takes 1-{limit} (it would clamp it)",
      "program-size": "{label}: {count} bytes of code (at most {limit})",
   ]

   /// A problem's words with its fields filled in.
   static func text(_ code: String, _ fields: [String: Json]) -> String
   {
      var made = ""
      var rest = ALL[code]![...]

      while let start = rest.firstIndex(of: "{"), let end = rest[start...].firstIndex(of: "}")
      {
         let field = rest[rest.index(after: start)..<end].split(separator: "!")
         let value = fields[String(field[0])] ?? nil
         made += rest[..<start]
         made += field.count > 1 ? JsonText.repr(value) : value.words
         rest = rest[rest.index(after: end)...]
      }

      return made + rest
   }
}
