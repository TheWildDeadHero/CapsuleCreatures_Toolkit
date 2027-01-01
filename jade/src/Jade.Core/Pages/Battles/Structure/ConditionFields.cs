using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The fields of a condition, a control for each kind of value.</summary>
internal sealed class ConditionFields(BattlePanel panel)
{
   private const string ALWAYS = "always";
   private const string DEN = Conditions.DEN;
   private const string CAP = Conditions.CAP;
   private const string KEPT_BY = Conditions.KEPT_BY;

   private static readonly Dictionary<string, string> tips = new()
   {
      ["residual"] = "Share of max HP lost at the end of each turn (e.g. 1/8); empty: none",
      ["escalating"] = "The residual grows by one share each turn, up to the cap",
      ["skip"] = "Odds of losing the turn before a move (n/m); a volatile also takes 'always'",
      ["cure"] = "Odds of being cured before a move (n/m)",
      ["turns"] = "Status: [min, max] turns it lasts (0 0: until cured). Others: the default duration (0: none)",
      ["immune_types"] = "Types it never affects",
      ["thawed_by_move"] = "A move with this flag cures it",
      ["thawed_by_hit"] = "A damaging hit of this type cures it",
      ["cured_on_switch"] = "Switching out cures it",
      ["color"] = "HUD colour index",
      ["tags"] = "Tags it gives its holder (Flags & Tags)",
      ["duration"] = "until_switch, one turn, or [min, max] turns (counted down; it ends at 0)",
      ["counts"] = "Where a [min, max] duration counts down",
      ["counter"] = "A counter slot for its logic (holder.counter(X))",
      ["word"] = "A word slot for its logic (holder.word(X))",
      ["clears_on"] = "Events that end it",
      ["passes"] = "Passed on when the holder switches out to pass its changes on",
      ["chain"] = "Consecutive uses succeed with odds 1 in den^n (n up to cap)",
      ["hud"] = "Start / end events reach the screen",
      ["layers"] = "Most layers it stacks to",
      ["bound_to"] = "Bound to the battler that started it: it ends when that one leaves the field or faints (a " +
                     "hold, a bind, a link); a passing switch hands it on",
   };

   /// <summary>Makes the controls.</summary>
   public Row node(BattleProject battle, string kind, string name, JsonObject one)
   {
      return Fields.row(ConditionKind.of(kind).fields.Select(field =>
      {
         Node made = control(battle, one, field.Key, field.Value, value => panel.edit(
            title_of(field.Key), () => Conditions.set(panel.project, kind, name, field.Key, value)));
         return made with { tip = tips.GetValueOrDefault(field.Key) };
      }));
   }

   private static string title_of(string key) => char.ToUpperInvariant(key[0]) + key[1..].Replace('_', ' ');

   private static Node control(BattleProject battle, JsonObject one, string key, ConditionField field,
                               Action<object?> set)
   {
      string title = title_of(key);
      object? value = one.get(key);
      return field switch
      {
         ConditionField.Switch => new Check(title, Checks.is_true(value), is_on => set(is_on)),
         ConditionField.Byte => Fields.number(title, value ?? 0L, 0, Checks.U8_MAX, number => set(number)),
         ConditionField.Layers => Fields.number(title, value ?? 1L, 1, Checks.U8_MAX, number => set(number)),
         ConditionField.Share or ConditionField.Odds or ConditionField.Skip => odds(title, value, field, set),
         ConditionField.Turns => pair(title, value, Checks.U8_MAX, set),
         ConditionField.Types => Fields.ticks(title, battle.names(BattleKinds.TYPES), texts(value),
                                              names => set(list(names))),
         ConditionField.Tags => Fields.ticks(title, Flags.names(battle, Flags.TAGS), texts(value),
                                             names => set(list(names))),
         ConditionField.Clears => Fields.ticks(title, VolatileCompiler.CLEARS_ON.Keys,
                                               value is JsonArray ? texts(value) : [.. VolatileCompiler.CLEARS_ON.Keys],
                                               names => set(list(names))),
         ConditionField.Type => Fields.optional_choice(title, battle.names(BattleKinds.TYPES), value as string, set),
         ConditionField.MoveFlag => Fields.optional_choice(title, Flags.names(battle, Flags.FLAGS), value as string,
                                                           set),
         ConditionField.Bound => Fields.optional_choice(title, VolatileCompiler.BOUND_TO, value as string, set),
         ConditionField.Escalating => escalating(title, value, set),
         ConditionField.Duration => duration(title, one, set),
         ConditionField.Counts => Fields.choice(title, VolatileCompiler.COUNTS,
                                                value as string ?? VolatileCompiler.COUNTS[0], set) with
         { enabled = one.array(Conditions.DURATION) is not null },
         _ => chain(title, battle, value as JsonObject, set),
      };
   }

   private static TextField odds(string title, object? value, ConditionField field, Action<object?> set)
   {
      return new TextField(title, value is true ? ALWAYS : Fields.shown(value), text =>
      {
         text = text.Trim();
         set(text.Length == 0 ? null : field == ConditionField.Skip && text == ALWAYS ? true : text);
      }) { placeholder = field == ConditionField.Skip ? $"{ALWAYS} or n/m" : "n/m" };
   }

   private static Row pair(string title, object? value, long most, Action<object?> set)
   {
      (long low, long high) = Given.is_pair(value, out long first, out long second) ? (first, second) : (0, 0);
      return new Row(Fields.number(title, low, 0, most, number => set(new JsonArray { number, high })),
                     Fields.number("to", high, 0, most, number => set(new JsonArray { low, number })));
   }

   private static Row escalating(string title, object? value, Action<object?> set)
   {
      object? cap = (value as JsonObject)?.get(CAP) ?? Conditions.DEFAULT_CAP;
      return new Row(new Check(title, Checks.is_true(value), is_on => set(is_on)),
                     Fields.number("cap", cap, 1, Checks.U8_MAX, number => set(new JsonObject { [CAP] = number })) with
                     { enabled = Checks.is_true(value) });
   }

   private static Row duration(string title, JsonObject one, Action<object?> set)
   {
      const string RANGE = Conditions.RANGE_DURATION;
      (string word, long low, long high) = Conditions.duration_of(one);
      bool is_range = word == RANGE;
      return new Row(
         Fields.choice(title, [.. VolatileCompiler.DURATIONS, RANGE], word,
                       name => set(name == RANGE ? new JsonArray { 1L, 1L } : name)),
         is_range ? Fields.number("from", low, 0, Checks.U8_MAX, number => set(new JsonArray { number, high })) : null,
         is_range ? Fields.number("to", high, 0, Checks.U8_MAX, number => set(new JsonArray { low, number })) : null);
   }

   private static Row chain(string title, BattleProject battle, JsonObject? value, Action<object?> set)
   {
      bool is_on = value is not null;
      JsonObject now = value ?? new JsonObject { [DEN] = (long)Conditions.MIN_CHAIN_DEN, [CAP] = 1L };
      return new Row(
         new Check(title, is_on, wanted => set(wanted ? now : null)),
         Fields.number("1 in den^n, den", now.get(DEN), Conditions.MIN_CHAIN_DEN, Checks.U8_MAX,
                       number => put(DEN, number)) with { enabled = is_on },
         Fields.number("cap", now.get(CAP), 1, Checks.U8_MAX, number => put(CAP, number)) with { enabled = is_on },
         Fields.optional_choice("kept by", Flags.names(battle, Flags.FLAGS), now.text(KEPT_BY),
                                name => put(KEPT_BY, name)) with { enabled = is_on }) { wraps = true };

      void put(string key, object? part)
      {
         JsonObject made = JsonValues.copy_object(now);
         made.put(key, part);
         set(made);
      }
   }

   private static List<string> texts(object? value) => (value as JsonArray)?.OfType<string>().ToList() ?? [];

   private static JsonArray list(List<string> names) => new(names);
}
