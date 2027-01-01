using System.Collections.Frozen;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Sequences;

/// <summary>How much of the engine's sequence player a game has.</summary>
/// <param name="tracks">Tracks of a stage.</param>
/// <param name="sprites">Sprite slots.</param>
/// <param name="affine">The first slots, which can scale and turn.</param>
public sealed record SequenceLimits(int tracks = 8, int sprites = 16, int affine = 4);

/// <summary>Compiles cutscenes and title screens (capsule.sequence/1).</summary>
public sealed class SequenceCompiler
{
   /// <summary>The schema of a sequence.</summary>
   public const string SCHEMA = "capsule.sequence/1";

   private const int MAX_STAGES = 128;
   private const int MAX_EXITS = 127;
   private const int MAX_NAMES = 255;
   private const int MAX_COMBOS = 255;
   private const int MAX_COMMANDS = 0xFFFF;
   private const int NO_TARGET = 0xFF;
   private const int EXIT_TARGET = 0x80;
   private const int U8_BITS = 8;
   private const int U16_BITS = 16;
   private const int MIN_SPEED = 2;
   private const int MAX_SPEED = 16;
   private const uint EXIT_ON_SONG_END = 4;

   private static readonly FrozenSet<string> top_keys =
      ["schema", "id", "exits", "conditions", "lists", "macros", "start", "stages"];

   private static readonly FrozenSet<string> stage_keys =
      ["name", "flags", "skip", "timeout", "on", "combos", "tracks", "fast_forward"];

   private static readonly string[] exits_of_stage = ["done", "skip", "timeout", "song_end"];
   private static readonly FrozenSet<string> on_keys = exits_of_stage.ToFrozenSet();
   private static readonly FrozenSet<string> combo_keys = ["held", "pressed", "to", "cond"];
   private static readonly FrozenSet<string> forward_keys = ["keys", "speed", "cond"];

   private static readonly FrozenDictionary<string, uint> stage_flags = new Dictionary<string, uint>
   {
      ["reset_visuals"] = 1, ["seed_on_press"] = 2, ["exit_on_song_end"] = EXIT_ON_SONG_END,
   }.ToFrozenDictionary();

   private readonly SequenceLimits limits;
   private readonly JsonArray stages;
   private readonly Dictionary<string, int> stage_places = [];
   private readonly HashSet<int> reached = [];
   private readonly CompiledSequence made;
   private readonly TrackCompiler track_compiler;

   private SequenceCompiler(JsonObject manifest, SequenceLimits limits, CodePage page)
   {
      this.limits = limits;
      check(manifest.Keys, top_keys, keys => $"unknown top-level keys {keys}");

      if (manifest.text("schema") != SCHEMA)
      {
         throw new ManifestError($"schema must be '{SCHEMA}'");
      }

      List<string> exits = named_list(manifest, "exits", MAX_EXITS);
      List<string> conditions = named_list(manifest, "conditions", MAX_NAMES);
      List<string> lists = named_list(manifest, "lists", MAX_NAMES);
      JsonObject macros = read_macros(manifest);
      stages = manifest.get("stages", new JsonArray()) as JsonArray ?? [];

      if (stages.Count is < 1 or > MAX_STAGES)
      {
         throw new ManifestError($"stages: 1..{MAX_STAGES} required");
      }

      for (int i = 0; i < stages.Count; i++)
      {
         string name = name_of(stages[i]);

         if (!stage_places.TryAdd(name, i))
         {
            throw new ManifestError($"stage {JsonText.repr(name)} defined twice");
         }
      }

      object? first = manifest.get("start", name_of(stages[0]));

      if (first is not string start || !stage_places.TryGetValue(start, out int place))
      {
         throw new ManifestError($"start: unknown stage {JsonText.repr(first)}");
      }

      reached.Add(place);
      made = new CompiledSequence
      {
         id = PythonValues.text_of(manifest.get("id", "sequence")), exits = exits, conditions = conditions,
         lists = lists, start = place,
      };
      track_compiler = new TrackCompiler(this, macros, page);
   }

   /// <summary>The sequence being made.</summary>
   internal CompiledSequence result => made;

   /// <summary>Compiles a sequence.</summary>
   /// <exception cref="ManifestError">It breaks a rule.</exception>
   public static CompiledSequence compile(JsonObject manifest, SequenceLimits? limits = null, CodePage? page = null)
   {
      JsonObject stripped = (JsonObject)Manifests.strip(manifest)!;
      return new SequenceCompiler(stripped, limits ?? new SequenceLimits(), page ?? CodePage.DEFAULT).run();
   }

   /// <summary>Refuses keys that mean nothing.</summary>
   internal static void check(IEnumerable<string> found, FrozenSet<string> known, Func<string, string> refusal)
   {
      List<string> unknown = found.Where(key => !known.Contains(key)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError(refusal(JsonText.repr(new JsonArray(unknown))));
      }
   }

   /// <summary>The number of a stage or an exit.</summary>
   internal int target(object? reference, string where)
   {
      if (reference is null)
      {
         return NO_TARGET;
      }

      if (reference is not string text || text.IndexOf(':') is not (int colon and >= 0))
      {
         throw new ManifestError($"{where}: target must be 'stage:<name>' or 'exit:<name>'");
      }

      (string kind, string name) = (text[..colon], text[(colon + 1)..]);

      switch (kind)
      {
         case "stage" when stage_places.TryGetValue(name, out int stage):
            reached.Add(stage);
            return stage;

         case "stage":
            throw new ManifestError($"{where}: unknown stage {JsonText.repr(name)}");

         case "exit":
            int exit = SequenceValues.place_of(made.exits, name);
            return exit >= 0 ? EXIT_TARGET | exit : throw new ManifestError(
               $"{where}: unknown exit {JsonText.repr(name)} (declare it in 'exits')");

         default:
            throw new ManifestError($"{where}: bad target kind {JsonText.repr(kind)}");
      }
   }

   /// <summary>The number of a condition, from 1.</summary>
   internal int condition(object? name, string where) => named(made.conditions, "condition", name, where);

   /// <summary>The number of a list, from 1.</summary>
   internal int list(object? name, string where) => named(made.lists, "list", name, where);

   /// <summary>A sprite's slot.</summary>
   internal uint sprite_slot(object? value, string where, bool is_affine = false)
   {
      uint slot = SequenceValues.unsigned(value, U8_BITS, where, "slot");
      int limit = is_affine ? limits.affine : limits.sprites;

      if (slot >= limit)
      {
         throw new ManifestError($"{where}: sprite slot {slot} >= {limit}" +
                                 (is_affine ? " (affine ramps use the first slots)" : ""));
      }

      made.used_sprites = Math.Max(made.used_sprites, (int)slot + 1);
      made.used_affine = is_affine ? Math.Max(made.used_affine, (int)slot + 1) : made.used_affine;
      return slot;
   }

   private static int named(IReadOnlyList<string> table, string kind, object? name, string where)
   {
      int place = SequenceValues.place_of(table, name);
      return place >= 0 ? place + 1 : throw new ManifestError(
         $"{where}: unknown {kind} {JsonText.repr(name)} (declare it in '{kind}s')");
   }

   private static List<string> named_list(JsonObject manifest, string key, int most)
   {
      List<string> names = SequenceValues.names(manifest.get(key, new JsonArray()), key);
      return names.Count <= most && names.Distinct().Count() == names.Count
         ? names : throw new ManifestError($"{key}: at most {most} unique names");
   }

   private static string name_of(object? stage)
   {
      return SequenceValues.entries(stage, "stages").text("name") ??
             throw new ManifestError("stages: a stage has no name");
   }

   private static JsonObject read_macros(JsonObject manifest)
   {
      JsonObject macros = SequenceValues.entries(manifest.get("macros", new JsonObject()), "macros");

      foreach ((string name, object? value) in macros)
      {
         JsonObject macro = SequenceValues.entries(value, "macros");

         if (macro.Keys.Any(key => key is not ("params" or "body")) || macro.get("body") is not JsonArray)
         {
            throw new ManifestError($"macro {JsonText.repr(name)}: needs 'body' (list) and optional 'params'");
         }
      }

      return macros;
   }

   private CompiledSequence run()
   {
      foreach (JsonObject stage in stages.objects())
      {
         compile_stage(stage);
      }

      foreach ((string name, int place) in stage_places.Where(stage => !reached.Contains(stage.Value)))
      {
         made.warnings.Add($"stage {JsonText.repr(name)} is unreachable");
      }

      return made.commands.Count <= MAX_COMMANDS ? made : throw new ManifestError("too many commands");
   }

   private void compile_stage(JsonObject stage)
   {
      string name = name_of(stage);
      string where = $"stage {JsonText.repr(name)}";
      check(stage.Keys, stage_keys, keys => $"{where}: unknown keys {keys}");
      JsonObject on = SequenceValues.entries(stage.get("on", new JsonObject()), where);
      check(on.Keys, on_keys, keys => $"{where}: unknown 'on' keys {keys}");
      uint flags = flags_of(stage, where);
      List<object?> tracks = SequenceValues.items(stage.get("tracks", new JsonArray()), where).ToList();

      if (tracks.Count < 1 || tracks.Count > limits.tracks)
      {
         throw new ManifestError($"{where}: 1..{limits.tracks} tracks required");
      }

      made.used_tracks = Math.Max(made.used_tracks, tracks.Count);
      int first_track = made.tracks.Count;

      for (int i = 0; i < tracks.Count; i++)
      {
         made.tracks.Add(made.commands.Count);
         made.commands.AddRange(track_compiler.compile(tracks[i], $"{where} track {i}"));
      }

      uint skip = SequenceValues.key_mask(stage.get("skip"), where);
      uint timeout = SequenceValues.unsigned(stage.get("timeout", 0L), U16_BITS, where, "timeout");
      check_exits(on, skip, timeout, (flags & EXIT_ON_SONG_END) != 0, where);
      (uint keys, uint speed, int condition) = fast_forward(stage.get("fast_forward"), where);
      int first_combo = made.combos.Count;
      int combos = add_combos(stage, where);
      List<int> targets = exits_of_stage.Select(key => target(on.get(key), where)).ToList();

      if (combos == 0 && targets.All(t => t == NO_TARGET))
      {
         made.warnings.Add($"{where}: stage has no exit (relies on goto commands)");
      }

      made.stages.Add(new SequenceStage(name,
      [
         (uint)first_track, (uint)tracks.Count, flags, skip, timeout, .. targets.Select(t => (uint)t),
         (uint)first_combo, (uint)combos, keys, speed, (uint)condition,
      ]));
   }

   private static uint flags_of(JsonObject stage, string where)
   {
      uint flags = 0;

      foreach (object? flag in SequenceValues.items(stage.get("flags", new JsonArray()), where))
      {
         flags |= flag is string name && stage_flags.TryGetValue(name, out uint bit) ? bit
            : throw new ManifestError($"{where}: unknown flag {JsonText.repr(flag)}");
      }

      return flags;
   }

   private void check_exits(JsonObject on, uint skip, uint timeout, bool ends_with_song, string where)
   {
      if (skip != 0 && !on.ContainsKey("skip"))
      {
         throw new ManifestError($"{where}: 'skip' keys set but no on.skip target");
      }

      if (timeout != 0 && !on.ContainsKey("timeout"))
      {
         throw new ManifestError($"{where}: 'timeout' set but no on.timeout target");
      }

      if (ends_with_song && !on.ContainsKey("song_end"))
      {
         throw new ManifestError($"{where}: exit_on_song_end needs an on.song_end target");
      }

      if (on.ContainsKey("song_end") && !ends_with_song)
      {
         made.warnings.Add($"{where}: on.song_end ignored without the exit_on_song_end flag");
      }
   }

   private (uint keys, uint speed, int condition) fast_forward(object? value, string where)
   {
      if (value is null)
      {
         return (0, 0, 0);
      }

      JsonObject given = SequenceValues.entries(value, where);
      check(given.Keys, forward_keys, keys => $"{where}: unknown fast_forward keys {keys}");
      uint mask = SequenceValues.key_mask(given.get("keys"), where);
      uint speed = SequenceValues.unsigned(given.get("speed", (long)MIN_SPEED), U8_BITS, where, "speed");

      if (mask == 0 || speed is < MIN_SPEED or > MAX_SPEED)
      {
         throw new ManifestError($"{where}: fast_forward needs keys and a speed of {MIN_SPEED}..{MAX_SPEED}");
      }

      return (mask, speed, given.get("cond") is object name ? condition(name, where) : 0);
   }

   private int add_combos(JsonObject stage, string where)
   {
      List<SequenceCombo> combos = SequenceValues.items(stage.get("combos", new JsonArray()), where)
                                                 .Select((c, i) => combo(c, $"{where} combo {i}")).ToList();

      for (int later = 0; later < combos.Count; later++)
      {
         for (int earlier = 0; earlier < later; earlier++)
         {
            if (shadows(combos[earlier], combos[later]))
            {
               throw new ManifestError($"{where}: combo {later} can never fire (shadowed by combo {earlier}; " +
                                       "list more specific combos first)");
            }
         }
      }

      if (made.combos.Count + combos.Count > MAX_COMBOS)
      {
         throw new ManifestError($"more than {MAX_COMBOS} combos in total");
      }

      made.combos.AddRange(combos);
      return combos.Count;
   }

   private SequenceCombo combo(object? value, string where)
   {
      JsonObject given = SequenceValues.entries(value, where);
      check(given.Keys, combo_keys, keys => $"{where}: unknown keys {keys}");
      uint held = SequenceValues.key_mask(given.get("held"), where);
      uint pressed = SequenceValues.key_mask(given.get("pressed"), where);

      if (held == 0 && pressed == 0)
      {
         throw new ManifestError($"{where}: combo needs 'held' and/or 'pressed' keys");
      }

      int number = given.get("cond") is object name ? condition(name, where) : 0;
      return new SequenceCombo(held, pressed, target(given.get("to"), where), number);
   }

   /// <summary>
   /// Whether a combination without a condition always fires before a later one: its held keys are among the later
   /// one's, and it presses nothing or at least what the later one presses.
   /// </summary>
   private static bool shadows(SequenceCombo earlier, SequenceCombo later)
   {
      return earlier.condition == 0 && (earlier.held & ~later.held) == 0 &&
             (earlier.pressed == 0 || (later.pressed != 0 && (later.pressed & ~earlier.pressed) == 0));
   }
}
