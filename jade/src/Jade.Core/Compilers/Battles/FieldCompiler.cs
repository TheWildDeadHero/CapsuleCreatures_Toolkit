using System.Text.RegularExpressions;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>An effect that lasts for a while in the field.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">Its label.</param>
/// <param name="unit">What its time is counted in.</param>
/// <param name="stack">What a second one does.</param>
/// <param name="expiry">The message at its end, or null.</param>
/// <param name="persists">Whether it is saved.</param>
internal sealed record FieldEffect(string name, string label, string unit, string stack, string? expiry, bool persists);

/// <summary>Something that runs every few steps.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">Its label.</param>
/// <param name="every">The steps between two runs.</param>
/// <param name="damage">What happens to a creature without hit points left.</param>
/// <param name="script">The script it runs, or null.</param>
internal sealed record StepEffect(string name, string label, int every, string damage, string? script);

/// <summary>Something a party member can do in the field.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">Its label.</param>
/// <param name="requires">The condition on the member, or null.</param>
/// <param name="target">What it is used on.</param>
/// <param name="target_name">The name of that.</param>
/// <param name="ask">Whether it asks first.</param>
/// <param name="prompt">Its own question, or null.</param>
/// <param name="script">The script it runs.</param>
internal sealed record FieldAction(string name, string label, string? requires, string target, string? target_name,
                                   bool ask, string? prompt, string script)
{
   /// <summary>The number of its condition.</summary>
   public int rule { get; init; }

   /// <summary>The question it asks.</summary>
   public string question => prompt ?? $"Use {label}?";
}

/// <summary>A flag or variable of the game.</summary>
/// <param name="kind">What it is: "flag" or "var".</param>
/// <param name="name">Its name.</param>
internal readonly record struct GameReference(string kind, string name)
{
   /// <summary>How expressions write it.</summary>
   public string word => $"{kind}.{name}";

   /// <summary>Its values.</summary>
   public Bounds range => kind == "flag" ? new Bounds(0, 1) : new Bounds(0, int.MaxValue);
}

/// <summary>What a battle's structure says about the field.</summary>
internal sealed class FieldInfo
{
   /// <summary>The condition for the leading member, or none.</summary>
   public int lead_rule { get; init; } = NONE16;

   /// <summary>The condition for the member whose hooks run, or none.</summary>
   public int hook_lead_rule { get; init; } = NONE16;

   /// <summary>The lasting effects.</summary>
   public required IReadOnlyList<FieldEffect> effects { get; init; }

   /// <summary>The step effects.</summary>
   public required IReadOnlyList<StepEffect> steps { get; init; }

   /// <summary>The actions.</summary>
   public required IReadOnlyList<FieldAction> actions { get; init; }

   /// <summary>The flags and variables that expressions read, by number.</summary>
   public required IReadOnlyList<GameReference> references { get; init; }

   /// <summary>The number of the first action's condition, or none.</summary>
   public int first_rule => actions.Count > 0 ? actions[0].rule : NONE16;
}

/// <summary>Compiles what a structure says about the field: lasting effects, step effects, actions and the
/// lead.</summary>
internal static partial class FieldCompiler
{
   /// <summary>The key of the leading member's rule.</summary>
   public const string LEAD = "lead";

   /// <summary>The key of the lasting effects.</summary>
   public const string EFFECTS = "field_effects";

   /// <summary>The key of the step effects.</summary>
   public const string STEPS = "step_effects";

   /// <summary>The key of the actions.</summary>
   public const string ACTIONS = "field_actions";

   /// <summary>The key of the hooks' condition.</summary>
   public const string HOOK_WHEN = "hook_when";

   /// <summary>What the names of variables of lasting effects start with.</summary>
   public const string EFFECT_VARIABLE = "field_effect_";

   /// <summary>What the names of scripts at an effect's end start with.</summary>
   public const string END_SCRIPT = "field_effect_end_";

   /// <summary>What the names of variables of step effects start with.</summary>
   public const string STEP_VARIABLE = "step_effect_";

   /// <summary>The variable that tells a step effect's script the member.</summary>
   public const string STEP_MEMBER = "step_effect_member";

   /// <summary>The variable that tells a step effect's script the outcome.</summary>
   public const string STEP_OUTCOME = "step_effect_outcome";

   /// <summary>The variable that tells a field action's script the member.</summary>
   public const string MEMBER_VARIABLE = "field_action_member";

   /// <summary>What the names of the scripts that ask start with.</summary>
   public const string ASK_SCRIPT = "field_action_ask_";

   /// <summary>The input for the member's passive.</summary>
   public const string PASSIVE = "passive";

   /// <summary>The moment conditions about members are for.</summary>
   public const string LEAD_TRIGGER = "script";

   /// <summary>The most lasting effects.</summary>
   public const int MAX_EFFECTS = 32;

   /// <summary>The most step effects.</summary>
   public const int MAX_STEPS = 16;

   /// <summary>The most actions.</summary>
   public const int MAX_ACTIONS = 32;

   /// <summary>The most letters of a label.</summary>
   public const int MAX_LABEL = 16;

   /// <summary>The most letters of a last message.</summary>
   public const int MAX_EXPIRY = 200;

   /// <summary>The most letters of a question.</summary>
   public const int MAX_PROMPT = 120;

   private const string SCRIPT = "script";
   private const string LABEL = "label";
   private const string MESSAGES = "messages";
   private const string ALLOW_EGGS = "allow_eggs";
   private const int MAX_REFERENCES = 64;

   /// <summary>What an effect's time is counted in.</summary>
   public static readonly IReadOnlyList<string> UNITS = ["steps", "minutes"];

   /// <summary>What a second use of an effect does.</summary>
   public static readonly IReadOnlyList<string> STACKS = ["refresh", "add", "refuse"];

   /// <summary>What an action can be used on.</summary>
   public static readonly IReadOnlyList<string> TARGETS = ["none", "behavior", "object", "tag"];

   /// <summary>What happens to a creature without hit points left.</summary>
   public static readonly IReadOnlyList<string> DAMAGE_RULES = ["faint", "survive"];

   /// <summary>The moments a step effect has messages for.</summary>
   public static readonly IReadOnlyList<string> STEP_MOMENTS = ["hurt", "survived", "fainted"];

   private static readonly HashSet<string> effect_keys = ["name", LABEL, "unit", "stack", "expiry", "persists"];
   private static readonly HashSet<string> lead_keys = ["when", HOOK_WHEN, ALLOW_EGGS];
   private static readonly HashSet<string> target_keys = TARGETS.Skip(1).ToHashSet();
   private static readonly HashSet<string> moment_keys = STEP_MOMENTS.ToHashSet();
   private static readonly HashSet<string> reserved_steps = ["member", "outcome"];

   private static readonly HashSet<string> action_keys =
      ["name", LABEL, "requires", "target", "ask", "prompt", SCRIPT, ALLOW_EGGS];

   private static readonly HashSet<string> step_keys =
      ["name", LABEL, "every", "damage", MESSAGES, SCRIPT, ALLOW_EGGS];

   /// <summary>The word for knowing a move.</summary>
   public static string move_word(string name) => "knows." + ident(name).ToLowerInvariant();

   /// <summary>The word for a passive.</summary>
   public static string passive_word(string name) => "passive." + ident(name).ToLowerInvariant();

   /// <summary>Compiles the lasting effects.</summary>
   public static List<FieldEffect> compile_effects(object? value, string where)
   {
      return named_entries(value, EFFECTS, MAX_EFFECTS, effect_keys, "records", where, (entry, name, place) =>
      {
         string label = label_of(entry, name, place);
         string unit = one_of(entry.get("unit"), UNITS, $"{place}.unit");
         string stack = one_of(entry.get("stack", STACKS[0]), STACKS, $"{place}.stack");
         string? expiry = optional_text(entry.get("expiry"), MAX_EXPIRY,
                                        $"{place}.expiry: a message of 1 to {MAX_EXPIRY} letters");
         return new FieldEffect(name, label, unit, stack, expiry, flag(entry, "persists", true, place));
      });
   }

   /// <summary>Compiles the step effects.</summary>
   public static List<StepEffect> compile_steps(object? value, IReadOnlyList<string?> messages, string where)
   {
      return named_entries(value, STEPS, MAX_STEPS, step_keys, "records", where, (entry, name, place) =>
      {
         if (reserved_steps.Contains(name))
         {
            throw new ManifestError($"{place}: {quote(name)} is taken (the implicit variable {STEP_VARIABLE}{name} " +
                                    $"is " +
                                    "the step effects' own)");
         }

         string label = label_of(entry, name, place);

         if (entry.get("every") is not (long and >= 1 and <= U16_MAX and var every))
         {
            throw new ManifestError($"{place}.every: the steps between two runs, 1 to {U16_MAX}");
         }

         string damage = one_of(entry.get("damage", DAMAGE_RULES[0]), DAMAGE_RULES, $"{place}.damage");
         JsonObject given = check_keys(entry.get(MESSAGES, new JsonObject()), moment_keys, $"{place}.{MESSAGES}");

         foreach (string moment in STEP_MOMENTS)
         {
            object? message = given.get(moment);

            if (message is not null && position(messages, message) < 0)
            {
               throw new ManifestError($"{place}.{MESSAGES}.{moment}: {quote(message)} is not one of the battle's " +
                                       "messages");
            }
         }

         return entry.get(SCRIPT) is null or string { Length: > 0 }
            ? new StepEffect(name, label, (int)every, damage, entry.text(SCRIPT))
            : throw new ManifestError($"{place}.script: the name of a game script (or leave it out)");
      });
   }

   /// <summary>Checks the actions; their conditions are compiled later.</summary>
   public static List<FieldAction> read_actions(object? value, string where)
   {
      return named_entries(value, ACTIONS, MAX_ACTIONS, action_keys, "records", where, (entry, name, place) =>
      {
         string label = label_of(entry, name, place);
         object? requires = entry.get("requires");

         if (requires is not null && (requires is not string condition || condition.Trim().Length == 0))
         {
            throw new ManifestError($"{place}.requires: an expression over a party member and the game state");
         }

         (string target, string? target_name) = target_of(entry.get("target"), $"{place}.target");
         bool ask = flag(entry, "ask", true, place);
         string? prompt = optional_text(entry.get("prompt"), MAX_PROMPT,
                                        $"{place}.prompt: a question of 1 to {MAX_PROMPT} letters");
         return entry.get(SCRIPT) is string { Length: > 0 } script
            ? new FieldAction(name, label, requires as string, target, target_name, ask, prompt, script)
            : throw new ManifestError($"{place}.script: the script it runs");
      });
   }

   private static (string target, string? name) target_of(object? value, string place)
   {
      if (value is null)
      {
         return (TARGETS[0], null);
      }

      JsonObject given = check_keys(value, target_keys, place);
      return given.Count == 1 && given.Values.First() is string { Length: > 0 } name
         ? (given.Keys.First(), name)
         : throw new ManifestError($"{place}: one of {{{string.Join(", ", TARGETS.Skip(1))}: NAME}}, or null (a menu " +
                                   "action)");
   }

   /// <summary>Reads a list of records with names of their own.</summary>
   /// <param name="value">The list, or null for none.</param>
   /// <param name="key">Its key.</param>
   /// <param name="most">The most records.</param>
   /// <param name="keys">The keys of a record.</param>
   /// <param name="what">What messages call the records.</param>
   /// <param name="where">The structure's name.</param>
   /// <param name="read">Makes one from its entry, name and place.</param>
   public static List<T> named_entries<T>(object? value, string key, int most, IReadOnlySet<string> keys, string what,
                                          string where, Func<JsonObject, string, string, T> read)
   {
      if (value is not (null or JsonArray) || (value is JsonArray all && all.Count > most))
      {
         throw new ManifestError($"{where}: {key} must be a list of at most {most} {what}");
      }

      List<T> found = [];
      HashSet<string> seen = [];

      foreach ((int i, object? one) in (value as JsonArray ?? []).Index())
      {
         string place = $"{where}: {key}[{i}]";
         JsonObject entry = check_keys(one, keys, place);

         if (!is_identifier(entry.get("name")) || seen.Contains(entry.text("name")!))
         {
            throw new ManifestError($"{place}: needs a name of its own (a lower-case identifier)");
         }

         string name = entry.text("name")!;
         T made = read(entry, name, place);
         seen.Add(name);
         found.Add(made);
      }

      return found;
   }

   /// <summary>A record's label: its name where nothing is said.</summary>
   public static string label_of(JsonObject entry, string name, string place)
   {
      return entry.get(LABEL, name) is string label && length(label) is >= 1 and <= MAX_LABEL
         ? label
         : throw new ManifestError($"{place}.label: 1 to {MAX_LABEL} letters");
   }

   private static string? optional_text(object? value, int most, string message)
   {
      return value is null ? null
         : value is string text && length(text) >= 1 && length(text) <= most ? text : throw new ManifestError(message);
   }

   /// <summary>Compiles the condition for the leading member; gives its number.</summary>
   public static int compile_lead(object? value, GrowthInfo growth, string where)
   {
      if (value is null)
      {
         return NONE16;
      }

      string place = $"{where}: {LEAD}";
      JsonObject given = check_keys(value, lead_keys, place);
      object? text = given.get("when");

      if (text is null && (given.get(HOOK_WHEN) is not null || given.ContainsKey(ALLOW_EGGS)))
      {
         return NONE16;
      }

      return text is string condition && condition.Trim().Length > 0
         ? growth.add(WhenRules.compile(text, new JsonArray([LEAD_TRIGGER]), growth.scope, place, LEAD))
         : throw new ManifestError($"{place}.when: an expression over a party member (the first one it holds for " +
                                   $"leads)");
   }

   /// <summary>Compiles the condition for the member whose hooks run; gives its number.</summary>
   public static int compile_hook_lead(object? value, GrowthInfo growth, string where)
   {
      object? text = (value as JsonObject)?.get(HOOK_WHEN);

      if (text is null)
      {
         return NONE16;
      }

      string place = $"{where}: {LEAD}.{HOOK_WHEN}";
      return text is string condition && condition.Trim().Length > 0
         ? growth.add(WhenRules.compile(text, new JsonArray([LEAD_TRIGGER]), growth.scope, place, LEAD))
         : throw new ManifestError($"{place}: an expression over a party member (the first one it holds for runs the " +
                                   "encounter hooks of its passive and held item)");
   }

   /// <summary>The flags and variables some texts read.</summary>
   public static List<GameReference> references_of(IEnumerable<string> texts)
   {
      return texts.SelectMany(text => game_reference().Matches(text)).Select(
         match => new GameReference(match.Groups[1].Value, match.Groups[2].Value)).Distinct().ToList();
   }

   /// <summary>Compiles the actions' conditions.</summary>
   /// <param name="value">The actions.</param>
   /// <param name="growth">The growth rules, which get the conditions.</param>
   /// <param name="names">The names of the battle.</param>
   /// <param name="where">The structure's name.</param>
   /// <param name="texts">Other expressions that read flags and variables.</param>
   public static (List<FieldAction> actions, List<GameReference> references) compile_actions(
      object? value, GrowthInfo growth, BattleNames names, string where, IEnumerable<string> texts)
   {
      List<FieldAction> actions = read_actions(value, where);
      List<GameReference> references = references_of(actions.Select(action => action.requires ?? "").Concat(texts));

      if (references.Count > MAX_REFERENCES)
      {
         throw new ManifestError($"{where}: {ACTIONS} and combine_methods read {references.Count} flags and " +
                                 $"variables " +
                                 $"(at most {MAX_REFERENCES})");
      }

      if (actions.Count == 0)
      {
         return (actions, references);
      }

      extend(growth.scope, names, references, where);
      JsonArray on = new([LEAD_TRIGGER]);
      return (actions.Select((action, i) => action with
      {
         rule = growth.add(WhenRules.compile(action.requires ?? "1", on, growth.scope,
                                             $"{where}: {ACTIONS}[{i}].requires",
                                             $"{ACTIONS}:{action.name}")),
      }).ToList(), references);
   }

   private static void extend(WhenScope scope, BattleNames names, List<GameReference> references, string where)
   {
      foreach ((int i, string move) in names["moves"].Index())
      {
         scope.inputs.TryAdd(move_word(move), new WhenInput(new Bounds(0, 1), InputKind.Knows, i));
      }

      if (scope.inputs.ContainsKey(PASSIVE))
      {
         throw new ManifestError($"{where}: a role or input named {quote(PASSIVE)} hides the field actions' passive " +
                                 "input; rename it");
      }

      IReadOnlyList<string> passives = names["passives"];
      scope.add(PASSIVE, new WhenInput(new Bounds(0, passives.Count), InputKind.Passive));

      foreach ((int i, string passive) in passives.Index())
      {
         scope.constants.TryAdd(passive_word(passive), i + 1);
      }

      foreach ((int i, GameReference reference) in references.Index())
      {
         scope.add(reference.word, new WhenInput(reference.range, InputKind.Game, i));
      }
   }

   /// <summary>The rules as C++.</summary>
   public static List<string> write(FieldInfo field)
   {
      List<string> lines =
      [
         "", "namespace capsule::battle {", "",
         $"const FieldRules kFieldRules = {{0x{field.lead_rule:X4}, {field.effects.Count}, {field.actions.Count}, " +
         $"0x{field.first_rule:X4}, {field.steps.Count}, 0, 0x{field.hook_lead_rule:X4}, 0}};",
         $"static_assert({field.effects.Count} <= script::kMaxFieldEffects);",
         $"static_assert({field.actions.Count} <= script::kMaxFieldActions);",
      ];

      if (field.steps.Count > 0)
      {
         lines.Add($"static_assert({field.steps.Count} <= script::kMaxStepEffects);");
      }

      return [.. lines, "", "} // namespace capsule::battle", ""];
   }

   /// <summary>The names' numbers.</summary>
   public static List<string> write_ids(FieldInfo field)
   {
      static IEnumerable<string> rows(string prefix, string what, IEnumerable<(string name, string label)> all)
      {
         return all.Select((one, i) => $"inline constexpr uint8_t {prefix}_{one.name.ToUpperInvariant()} = {i};   " +
                              $"///< {what} {one.label}.");
      }

      List<string> lines =
      [
         .. rows("FIELD_EFFECT", "Field effect", field.effects.Select(one => (one.name, one.label))),
         $"inline constexpr int NUM_FIELD_EFFECTS = {field.effects.Count};",
      ];

      if (field.actions.Count > 0)
      {
         lines.AddRange(rows("FIELD_ACTION", "Field action", field.actions.Select(one => (one.name, one.label))));
         lines.Add($"inline constexpr int NUM_FIELD_ACTIONS = {field.actions.Count};");
      }

      if (field.steps.Count > 0)
      {
         lines.AddRange(rows("STEP_EFFECT", "Step effect", field.steps.Select(one => (one.name, one.label))));
         lines.Add($"inline constexpr int NUM_STEP_EFFECTS = {field.steps.Count};");
      }

      return [.. lines, ""];
   }

   [GeneratedRegex(@"(?<![A-Za-z0-9_.])(flag|var)\.([A-Za-z_][A-Za-z0-9_]*)")]
   private static partial Regex game_reference();
}
