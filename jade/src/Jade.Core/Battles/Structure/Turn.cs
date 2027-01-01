using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One end-of-turn phase as the Turn page shows it.</summary>
internal sealed record PhaseRow(int index, string? run, List<string>? sources, List<string> runs, string? each,
                                bool is_default);

/// <summary>What decides the order of a turn, and what runs at its end.</summary>
internal static class Turn
{
   public const string KEY = "turn";
   public const string BRACKETS = "brackets";
   public const string TIE = "tie";
   public const string END = "end_of_turn";
   public const string ORDER = "effect_order";
   public const string SWITCHING = "switching";
   public const string BATTLERS = "battlers";
   public const string MOVE_BRACKET = "move";
   private const string RUN = "run";
   private const string SOURCES = "sources";
   private const string EACH = "each";
   private const string WHERE = "battle";

   /// <summary>The settings with a fixed set of words.</summary>
   public static readonly OrderedDictionary<string, IReadOnlyList<string>> CHOICES = new()
   {
      [TIE] = TurnCompiler.TIE_RULES, [$"{SWITCHING}.send_out"] = TurnCompiler.SEND_ORDERS,
      [$"{SWITCHING}.switch_in"] = TurnCompiler.SWITCH_IN_ORDERS,
   };

   private static readonly Dictionary<string, string> notes = new()
   {
      ["weather"] = "the weather's residual and countdown",
      [BATTLERS] = "each active battler's residual hooks, by source (its statuses, volatiles, ...)",
      ["sides"] = "each side condition's residual and countdown",
      ["field"] = "each field condition's residual and countdown",
      ["regen"] = "the resources' end-of-turn amounts",
      ["delayed"] = "the pending effects of `delay` count down; one that is due lands (its move's land phase " +
                    "runs); needed when the logic uses delay",
   };

   public static List<string> bracket_names() => TurnCompiler.default_turn().child(BRACKETS)!.Keys.ToList();

   /// <summary>What an end-of-turn phase does.</summary>
   public static string note_of(string run)
   {
      string times = TurnCompiler.ONCE_PHASES.Contains(run) ? " (exactly once)"
         : run == BATTLERS ? " (at least once)" : run == "delayed" ? " (at most once)" : "";
      return notes.GetValueOrDefault(run, "an end-of-turn phase of the engine") + times;
   }

   /// <summary>The turn rules with the engine's defaults, and the paths the defaults give.</summary>
   public static (JsonObject value, HashSet<string> usual) value_of(BattleProject project)
   {
      JsonObject given = project.data_of(KEY).child(KEY) ?? [];
      JsonObject value = TurnCompiler.default_turn();
      HashSet<string> usual = [];

      foreach (string key in value.Keys.ToList())
      {
         if (value.child(key) is JsonObject part && (!given.ContainsKey(key) || given.child(key) is not null))
         {
            JsonObject own = given.child(key) ?? [];

            foreach (string name in part.Keys.ToList())
            {
               if (own.ContainsKey(name))
               {
                  part[name] = JsonValues.copy(own[name]);
               }
               else
               {
                  usual.Add($"{key}.{name}");
               }
            }
         }
         else if (given.ContainsKey(key))
         {
            value[key] = JsonValues.copy(given[key]);
         }
         else
         {
            usual.Add(key);
         }
      }

      return (value, usual);
   }

   public static void compile(BattleProject project)
   {
      TurnCompiler.compile_turn(Manifests.strip(project.data_of(KEY).get(KEY)), WHERE);
   }

   public static string? problem_of(BattleProject project) => Guarded.problem_of(() => compile(project));

   /// <summary>Sets the bracket of an action: a number, or the move's own priority.</summary>
   public static void set_bracket(BattleProject project, string name, object? value)
   {
      if (!bracket_names().Contains(name))
      {
         throw new DocumentError($"no bracket {JsonText.repr(name)} (brackets: {string.Join(", ", bracket_names())})");
      }

      bool is_move = name == MOVE_BRACKET;

      if (value is not null && !(is_move && value as string == TurnCompiler.MOVE_PRIORITY) &&
          value is not (long and >= TurnCompiler.MIN_BRACKET and <= TurnCompiler.MAX_BRACKET))
      {
         throw new DocumentError($"bracket {name}: {TurnCompiler.MIN_BRACKET} to {TurnCompiler.MAX_BRACKET}" +
                                 (is_move ? $" or '{TurnCompiler.MOVE_PRIORITY}'" : "") +
                                 $", got {JsonText.repr(value)}");
      }

      guarded(project, turn => turn.child_or_new(BRACKETS).put(name, value));
   }

   public static void set_choice(BattleProject project, string key, string? value)
   {
      if (!CHOICES.TryGetValue(key, out IReadOnlyList<string>? words))
      {
         throw new DocumentError($"no turn setting {JsonText.repr(key)} ({string.Join(", ", CHOICES.Keys)})");
      }

      if (value is not null && !words.Contains(value))
      {
         throw new DocumentError($"{key}: one of {string.Join(", ", words)}, got {JsonText.repr(value)}");
      }

      guarded(project, turn => (key == TIE ? turn : turn.child_or_new(SWITCHING)).put(key.Split('.')[^1], value));
   }

   public static List<string> effect_order(BattleProject project) => value_of(project).value.texts(ORDER);

   public static void set_effect_order(BattleProject project, IReadOnlyList<string>? order)
   {
      if (order is not null && !order.Order(StringComparer.Ordinal)
                                     .SequenceEqual(TurnCompiler.SOURCES.Order(StringComparer.Ordinal)))
      {
         throw new DocumentError($"effect_order lists every source once ({string.Join(", ", TurnCompiler.SOURCES)})");
      }

      guarded(project, turn => turn.put(ORDER, order is null ? null : new JsonArray(order)));
   }

   public static void move_source(BattleProject project, string name, int by)
   {
      List<string> order = effect_order(project);
      int from = order.IndexOf(name);

      if (from < 0)
      {
         throw new DocumentError($"no source {JsonText.repr(name)} ({string.Join(", ", order)})");
      }

      if (from + by >= 0 && from + by < order.Count)
      {
         order.RemoveAt(from);
         order.Insert(from + by, name);
         set_effect_order(project, order);
      }
   }

   public static List<PhaseRow> phases(BattleProject project)
   {
      (JsonObject value, HashSet<string> usual) = value_of(project);
      return (value.array(END) ?? []).Select((one, i) =>
      {
         JsonObject phase = one as JsonObject ?? [];
         string? run = phase.text(RUN);
         List<string>? own = phase.array(SOURCES) is null ? null : phase.texts(SOURCES);
         return new PhaseRow(i, run, own, run == BATTLERS ? own ?? value.texts(ORDER) : [],
                             run is not null && TurnCompiler.EACH_PHASES.Contains(run)
                                ? phase.text(EACH) ?? TurnCompiler.PHASE_EACH[0] : null, usual.Contains(END));
      }).ToList();
   }

   public static void add_phase(BattleProject project, string run, int? at = null)
   {
      if (!TurnCompiler.END_PHASES.Contains(run))
      {
         throw new DocumentError($"no phase {JsonText.repr(run)} ({string.Join(", ", TurnCompiler.END_PHASES)})");
      }

      if (phases(project).Count >= TurnCompiler.MAX_END_PHASES)
      {
         throw new DocumentError($"at most {TurnCompiler.MAX_END_PHASES} end-of-turn phases (the engine's limit)");
      }

      guarded(project, _ => live_phases(project).insert(new JsonObject { [RUN] = run }, at));
   }

   /// <summary>Adds a phase that is not there yet.</summary>
   public static void need_phase(BattleProject project, string run)
   {
      if (phases(project).All(row => row.run != run))
      {
         add_phase(project, run);
      }
   }

   public static void remove_phase(BattleProject project, int index)
   {
      phase(project, index);
      guarded(project, _ => live_phases(project).RemoveAt(index));
   }

   public static void move_phase_to(BattleProject project, int index, int to)
   {
      JsonObject one = phase(project, index);
      JsonArray list = live_phases(project);

      if (to >= 0 && to < list.Count && to != index)
      {
         guarded(project, _ =>
         {
            list.RemoveAt(index);
            list.Insert(to, one);
         });
      }
   }

   public static void set_phase_sources(BattleProject project, int index, IReadOnlyList<string>? names)
   {
      JsonObject one = phase(project, index);

      if (one.text(RUN) != BATTLERS)
      {
         throw new DocumentError($"only a {BATTLERS} phase lists sources");
      }

      if (names is not null && (names.Count == 0 || names.Distinct().Count() != names.Count ||
                                names.Any(name => !TurnCompiler.SOURCES.Contains(name))))
      {
         throw new DocumentError(
            $"sources: a non-empty list of distinct sources ({string.Join(", ", TurnCompiler.SOURCES)})");
      }

      guarded(project, _ => one.put(SOURCES, names is null ? null : new JsonArray(names)));
   }

   public static void set_phase_each(BattleProject project, int index, string? each)
   {
      JsonObject one = phase(project, index);

      if (one.text(RUN) is not string run || !TurnCompiler.EACH_PHASES.Contains(run))
      {
         throw new DocumentError(
            $"only a {string.Join(" or ", TurnCompiler.EACH_PHASES)} phase says for whom its residual runs");
      }

      if (each is not null && !TurnCompiler.PHASE_EACH.Contains(each))
      {
         throw new DocumentError($"each: one of {string.Join(", ", TurnCompiler.PHASE_EACH)}, got " +
                                 JsonText.repr(each));
      }

      guarded(project, _ => one.put(EACH, each));
   }

   /// <summary>Puts a part, or the whole turn, back to the engine's defaults.</summary>
   public static void reset(BattleProject project, string key)
   {
      if (key == KEY)
      {
         project.data_of(KEY).Remove(KEY);
         return;
      }

      if (!TurnCompiler.default_turn().ContainsKey(key))
      {
         throw new DocumentError($"no turn part {JsonText.repr(key)} " +
                                 $"({string.Join(", ", TurnCompiler.default_turn().Keys)})");
      }

      if (project.data_of(KEY).child(KEY)?.ContainsKey(key) == true)
      {
         guarded(project, turn => turn.Remove(key));
      }
   }

   private static void guarded(BattleProject project, Action<JsonObject> change)
   {
      string? before = problem_of(project);
      change(project.data_of(KEY).child_or_new(KEY));

      if (before is null && problem_of(project) is string now)
      {
         throw new DocumentError(now);
      }
   }

   private static JsonArray live_phases(BattleProject project)
   {
      JsonObject turn = project.data_of(KEY).child_or_new(KEY);

      if (turn.array(END) is null)
      {
         turn[END] = JsonValues.copy(value_of(project).value[END]);
      }

      return turn.array(END)!;
   }

   private static JsonObject phase(BattleProject project, int index)
   {
      JsonArray list = live_phases(project);
      return index >= 0 && index < list.Count && list[index] is JsonObject one ? one
         : throw new DocumentError($"no end-of-turn phase {index} (0-{list.Count - 1})");
   }
}
