using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

/// <summary>What the effect compiler says; {name} is replaced by a value, {name!r} by the quoted value.</summary>
internal static partial class EffectMessages
{
   private static readonly Dictionary<string, string> templates = new()
   {
      ["syntax"] = "{text}",
      ["duplicate-owner"] = "{kind} {name!r} has logic twice",
      ["unknown-owner"] = "unknown {kind} {name!r} (not in the structure's {list})",
      ["duplicate-sub"] = "sub {name!r} is defined twice",
      ["unknown-hook"] = "unknown hook {name!r}",
      ["hook-owner"] = "a {kind} cannot have `on {hook}`",
      ["move-hook"] = "moves use phases ({phases}), not `on {hook}`",
      ["phase-owner"] = "only moves have phases (`{phase}`); write `on {phase}`",
      ["unknown-point"] = "unknown point {name!r}",
      ["unknown-sub"] = "unknown sub {name!r}",
      ["recursion"] = "recursion: {cycle} (subs may not call themselves)",
      ["call-depth"] = "sub calls nest {depth} deep (at most {limit})",
      ["unknown-name"] = "unknown name {name!r}",
      ["ambiguous-name"] = "{name!r} is ambiguous ({kinds}); compare it with a value of the kind meant",
      ["unknown-id"] = "unknown {what} {name!r}",
      ["no-list"] = "the structure declares no {list} (needed for {name!r})",
      ["id-range"] = "{what} {name!r} has id {id}, above {limit}",
      ["unknown-ref"] = "unknown reference {ref!r}",
      ["ref-arg"] = "{ref!r} {need}",
      ["unknown-subject"] = "unknown subject {name!r}",
      ["not-writable"] = "{ref!r} cannot be written (writable: counters, words, status_counter, status_aux, roles)",
      ["unknown-function"] = "unknown function {name!r}",
      ["arity"] = "{name}() takes {want} argument(s), got {got}",
      ["redeclared"] = "{name!r} is already declared here",
      ["reserved"] = "{name!r} is a reserved word",
      ["undeclared"] = "assignment to {name!r}, which is not declared (use let)",
      ["too-many-locals"] = "{label}: needs {count} locals (at most {limit})",
      ["stack-depth"] = "{label}: needs {count} operand stack slots (at most {limit})",
      ["repeat-bound"] = "repeat max must be 1-{limit}, got {value}",
      ["yield-context"] =
         "{what} only in a top-level phase (a move's use / hit / after_move, a condition's residual)",
      ["damage-context"] = "damage only in a move's hit or land phase",
      ["target-context"] = "set_target only in a move's target phase",
      ["no-value"] = "modify needs a hook with a value ({hook} has none)",
      ["per-foe"] = "per_foe is a switch_in or try_switch handler's mark (not {hook}'s)",
      ["none-kind"] = "none stands for no {kinds}: compare it with one (or give it where one is expected)",
      ["unstored-role"] = "role {name!r} is not stored (\"stored\": false: computed on read); it cannot be written",
      ["no-result"] = "{what} is not a verdict of {hook}",
      ["pure"] = "point handlers are pure: {what} is not allowed",
      ["pure-hook"] = "{hook} handlers are pure (the AI runs them to score moves): {what} is not allowed",
      ["absorb-context"] = "absorb only in a before_damage handler (a decoy taking the hit)",
      ["recruit-context"] = "recruit only in an item's use_battle handler (the battle's Item action)",
      ["keep-context"] = "keep_item only in an item's use_battle handler (the battle's Item action)",
      ["rate-range"] = "recruit's rate is {lo} to {hi} (recruit_odds' rate_bonus input), got {value}",
      ["encounter-context"] =
         "{what} only in an encounter or encounter_made handler (an encounter roll out of battle)",
      ["steps-context"] = "field.step_effect only in a steps handler (a step effect's run out of battle)",
      ["combine-context"] = "{what} only in a combine handler (a combination out of battle)",
      ["unknown-input"] =
         "unknown input {name!r} (input.N with N below {limit}, or a slot role of the methods: {roles})",
      ["unknown-item-slot"] = "unknown item slot {name!r} (one of the methods' item slots, or METHOD.ROLE: {roles})",
      ["inherit-role"] = "{what}: role {name!r} cannot be inherited ({why})",
      ["reroll-context"] = "encounter_reroll only in an encounter_made handler (after the pick)",
      ["encounter-target"] =
         "on encounter has no creature yet: target is the holder itself, so {ref} is not written there " +
         "(write it in on encounter_made, or through holder on purpose)",
      ["encounter-arg"] = "{what}'s {which} can reach {lo}..{hi}; it takes {min}..{max}",
      ["field-effect-amount"] = "field_effect start: the amount is {amount}; it is 1 to {max}",
      ["point-subject"] = "point handlers read holder, other, user or target only (not {name!r})",
      ["hook-budget"] = "{label}: worst case {count} events (a hook program allows {limit})",
      ["step-budget"] = "{label}: a segment between yields can emit {count} events (at most {limit} per step)",
      ["too-many-types"] = "set_types takes 1-{limit} types",
      ["too-many-tags"] = "an owner gives at most {limit} tags",
      ["unreachable"] = "unreachable statement",
      ["saturation"] = "{what} can reach [{lo}, {hi}] and saturate at the int32 limits",
      ["odds-range"] = "odds() operand {which} can reach {hi}; the engine takes 1-{limit} (it would clamp it)",
      ["program-size"] = "{label}: {count} bytes of code (at most {limit})",
   };

   /// <summary>A message with its values.</summary>
   public static string format(string code, IReadOnlyList<(string name, object? value)> values)
   {
      return field().Replace(templates[code], found =>
      {
         object? value = values.First(one => one.name == found.Groups[1].Value).value;
         return found.Groups[2].Success || value is null ? JsonText.repr(value) : value.ToString()!;
      });
   }

   [GeneratedRegex(@"\{(\w+)(!r)?\}")]
   private static partial Regex field();
}
