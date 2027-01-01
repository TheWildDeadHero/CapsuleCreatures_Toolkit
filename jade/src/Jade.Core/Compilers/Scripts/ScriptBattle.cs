using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>An effect of the field that runs out after steps or minutes.</summary>
internal sealed record FieldEffect(string name, string label, int unit, int stack, string? expiry, int flags);

/// <summary>Something that happens to the party every few steps.</summary>
internal sealed record StepEffect(string name, string label, int every, int damage, IReadOnlyList<int> messages,
                                  string? script);

/// <summary>Something a party member does in the field.</summary>
internal sealed record FieldAction(string name, string label, string requires, string target, string? target_name,
                                   bool asks, string prompt, string script);

/// <summary>A way to combine party members.</summary>
/// <param name="name">Its name.</param>
/// <param name="least">The fewest inputs.</param>
/// <param name="most">The most inputs.</param>
/// <param name="items">Whether each input is an item instead of a creature.</param>
/// <param name="offers">Whether the player picks the result.</param>
/// <param name="from_boxes">Whether it takes creatures out of the storage.</param>
internal sealed record CombineMethod(string name, int least, int most, IReadOnlyList<bool> items, bool offers,
                                     bool from_boxes);

/// <summary>A way to call a contact.</summary>
internal sealed record CallMethod(string name, bool is_incoming);

/// <summary>What scripts name of a game's battle data.</summary>
internal sealed class ScriptBattle
{
   /// <summary>The units a field effect runs out by.</summary>
   public static readonly IReadOnlyList<string> UNITS = ["steps", "minutes"];

   /// <summary>What a field action may be about, by the engine's numbers.</summary>
   public static readonly IReadOnlyList<string> TARGETS = ["none", "behavior", "object", "tag"];

   /// <summary>The moments of a call that may run a script.</summary>
   public static readonly IReadOnlyList<string> CALL_EVENTS = ["ring", "arrive", "lose"];

   private const int MAX_FIELD_EFFECTS = 32;
   private const int MAX_EXPIRY = 200;
   private const int MAX_ACTIONS = 32;
   private const int MAX_PROMPT = 120;
   private const int MAX_STEP_EFFECTS = 16;
   private const int NO_MESSAGE = 0xFF;
   private const int MAX_METHODS = 16;
   private const int MAX_INPUTS = 8;
   private const int MAX_NAME = 24;
   private const string EACH_NAME = "needs a name of its own (a lower-case identifier)";

   private static readonly string[] stacks = ["refresh", "add", "refuse"];
   private static readonly string[] damages = ["faint", "survive"];
   private static readonly string[] step_moments = ["hurt", "survived", "fainted"];
   private static readonly string[] call_moments = ["answered", "unanswered", "arrived", "lost"];
   private static readonly string[] afterwards = ["kept", "consumed", "changed"];

   private static readonly string[] engine_messages =
   [
      "appeared", "party_challenge", "send_out", "party_sends", "come_back", "used_move", "missed", "no_effect",
      "super_effective", "not_very_effective", "critical", "hit_count", "fainted", "stat_up", "stat_up2", "stat_down",
      "stat_down2", "stat_max", "stat_min", "confused", "confusion_hit", "confusion_end", "became_confused",
      "already_confused", "flinched", "protected", "protect_start", "recoil", "drained", "healed", "hp_full", "failed",
      "no_target", "passive", "item_used", "absorbed", "exp_gained", "level_up", "learned", "not_learned", "got_away",
      "cant_escape", "escape_blocked", "party_defeated", "reward", "out_of_creatures", "no_usable_move", "blocked",
   ];

   private static readonly string[] optional_messages =
   [
      "super_effective", "not_very_effective", "hit_count", "confused", "confusion_hit", "confusion_end",
      "became_confused", "already_confused", "flinched", "protected", "protect_start", "recoil", "drained", "healed",
      "hp_full",
   ];

   private static readonly string[] reserved_inputs =
   [
      "level_sum", "level_avg", "level_min", "level_max", "same_species", "count", "cand", "result", "sp", "type",
      "flag", "var",
   ];

   private readonly JsonObject data;
   private readonly string where;

   private ScriptBattle(BattleManifest battle, string path)
   {
      data = battle.data;
      where = battle.structure_name;
      files = battle.files;
      layout = guarded(() => RecordLayout.of(battle), "");
      items = names("items");
      shops = names("shops");
      field_effects = guarded(read_field_effects, $"cannot read the field effects of {path}: ");
      field_actions = guarded(read_field_actions, $"cannot read the field actions of {path}: ");
      combine_methods = guarded(read_methods, $"cannot read the combination methods of {path}: ");
      step_effects = guarded(read_step_effects, $"cannot read the step effects of {path}: ");
      nurseries = guarded(read_nurseries, $"cannot read the eggs of {path}: ");
      (contact_lists, call_methods) = guarded(read_calls, $"cannot read the calls of {path}: ");
   }

   /// <summary>The files read.</summary>
   public IReadOnlyList<string> files { get; }

   /// <summary>The creatures' record.</summary>
   public RecordLayout layout { get; }

   /// <summary>The items' names.</summary>
   public IReadOnlyList<string> items { get; }

   /// <summary>The shops' names.</summary>
   public IReadOnlyList<string> shops { get; }

   /// <summary>The timed effects of the field.</summary>
   public IReadOnlyList<FieldEffect> field_effects { get; }

   /// <summary>The field actions.</summary>
   public IReadOnlyList<FieldAction> field_actions { get; }

   /// <summary>The combination methods.</summary>
   public IReadOnlyList<CombineMethod> combine_methods { get; }

   /// <summary>The step effects.</summary>
   public IReadOnlyList<StepEffect> step_effects { get; }

   /// <summary>The nurseries' names.</summary>
   public IReadOnlyList<string> nurseries { get; }

   /// <summary>The contact lists' names.</summary>
   public IReadOnlyList<string> contact_lists { get; }

   /// <summary>The ways to call a contact.</summary>
   public IReadOnlyList<CallMethod> call_methods { get; }

   /// <summary>Whether creatures lay eggs.</summary>
   public bool has_eggs => data.child("eggs") is not null;

   /// <summary>The script a hatching egg runs, or null.</summary>
   public string? hatch_script => data.child("eggs")?.text("hatch_script");

   /// <summary>The script a moment of a call runs, or null.</summary>
   public string? call_script(string moment) => data.child("calls")?.child("scripts")?.text(moment);

   /// <summary>Reads a game's battle data.</summary>
   /// <param name="path">Its battle.json, as messages name it.</param>
   /// <exception cref="ScriptError">A file cannot be read or breaks a rule.</exception>
   public static ScriptBattle load(string path)
   {
      return new ScriptBattle(guarded(() => BattleManifest.load(path), $"cannot read battle manifest {path}: "), path);
   }

   /// <summary>The creatures' record of a battle.</summary>
   /// <param name="path">Its battle.json, as messages name it.</param>
   /// <exception cref="ScriptError">A file cannot be read or breaks a rule.</exception>
   public static RecordLayout layout_of(string path)
   {
      BattleManifest battle = guarded(() => BattleManifest.load(path), $"cannot read battle manifest {path}: ");
      return guarded(() => RecordLayout.of(battle), "");
   }

   /// <summary>The creatures' record of a game without battle data.</summary>
   /// <param name="path">Its record layout file, as messages name it.</param>
   /// <exception cref="ScriptError">The file cannot be read or breaks a rule.</exception>
   public static RecordLayout layout_file(string path) => guarded(() => RecordLayout.load(path), "");

   /// <summary>The expressions that may read flags and variables, in the engine's order.</summary>
   public IEnumerable<string> expressions()
   {
      List<object?> found = [];

      foreach (object? method in entries(data.get("combine_methods")))
      {
         foreach (object? slot in entries(part(method, "inputs", "slots")))
         {
            found.AddRange([part(slot, "requires"), part(slot, "quantity")]);
         }

         found.AddRange([part(method, "odds", "value"), part(method, "fee", "value"), part(method, "level")]);

         foreach (object? rule in entries(part(method, "results")))
         {
            found.AddRange([part(rule, "when"), part(rule, "chance", "value"), part(rule, "weight")]);
            found.AddRange(entries(part(rule, "recipe")).Select(input => part(input, "when")));
            object? pick = part(rule, "pick");
            found.AddRange([pick is string ? pick : part(pick, "where"), part(rule, "expression")]);
         }

         found.AddRange(entries(part(method, "lists")).Select(list => part(list, "amount")));
      }

      object? calls = data.get("calls");

      foreach (object? nursery in entries(data.get("nurseries")).Prepend(data.get("nursery")))
      {
         found.AddRange([part(nursery, "gain", "value"), part(nursery, "fee", "value")]);
      }

      found.AddRange(entries(part(calls, "lists")).Select(list => part(list, "accepts")));

      foreach (object? method in entries(part(calls, "methods")))
      {
         object? arrives = part(method, "arrives");
         found.AddRange([part(method, "requires"), part(method, "odds", "value"), part(method, "fee", "value"),
                         part(arrives, "after"), part(arrives, "odds", "value"), part(method, "rest")]);
         found.AddRange(call_moments.SelectMany(moment => entries(part(method, "changes", moment)))
                                    .Select(change => part(change, "value")));
      }

      return found.OfType<string>();
   }

   private static T guarded<T>(Func<T> read, string message)
   {
      try
      {
         return read();
      }
      catch (ManifestError e)
      {
         throw new ScriptError(message + e.Message);
      }
   }

   private static object? part(object? value, params ReadOnlySpan<string> keys)
   {
      foreach (string key in keys)
      {
         value = (value as JsonObject)?.get(key);
      }

      return value;
   }

   private static IEnumerable<object?> entries(object? value) => value as JsonArray ?? [];

   private static string choice(JsonObject from, string key, IReadOnlyList<string> allowed, string? missing, string at)
   {
      return from.get(key, missing) is string value && allowed.Contains(value)
         ? value
         : throw new ManifestError($"{at}.{key}: one of {string.Join(", ", allowed)}");
   }

   private static bool is_short_text(object? value, int longest)
   {
      return value is string { Length: > 0 } text && BattleManifest.characters(text) <= longest;
   }

   private List<string> names(string key)
   {
      return entries(data.get(key)).OfType<JsonObject>().Select(entry => entry.text("name") ?? "None").ToList();
   }

   /// <summary>Reads a list of records, each with a name of its own.</summary>
   private List<T> records<T>(string key, int most, string what, IReadOnlyList<string> keys,
                              Func<JsonObject, string, string, T> read)
   {
      object? source = data.get(key);

      if (source is not null and not JsonArray || (source as JsonArray)?.Count > most)
      {
         throw new ManifestError($"{where}: {key} must be a list of at most {most} {what}");
      }

      HashSet<string> seen = [];
      List<T> found = [];

      foreach ((int i, object? entry) in entries(source).Index())
      {
         string at = $"{where}: {key}[{i}]";
         JsonObject record = BattleManifest.check_keys(entry, keys, at);
         string? name = record.text("name");
         found.Add(name is not null && BattleManifest.is_identifier(name) && seen.Add(name)
                      ? read(record, name, at)
                      : throw new ManifestError($"{at}: {EACH_NAME}"));
      }

      return found;
   }

   private List<FieldEffect> read_field_effects()
   {
      return records("field_effects", MAX_FIELD_EFFECTS, "records",
                     ["name", "label", "unit", "stack", "expiry", "persists"], (entry, name, at) =>
      {
         string label = BattleManifest.label_of(entry, name, at);
         int unit = ScriptVmTable.index_of(UNITS, choice(entry, "unit", UNITS, null, at));
         int stack = Array.IndexOf(stacks, choice(entry, "stack", stacks, stacks[0], at));
         object? expiry = entry.get("expiry");

         if (expiry is not null && !is_short_text(expiry, MAX_EXPIRY))
         {
            throw new ManifestError($"{at}.expiry: a message of 1 to {MAX_EXPIRY} letters");
         }

         return entry.get("persists", true) is bool persists
            ? new FieldEffect(name, label, unit, stack, (string?)expiry, persists ? 1 : 0)
            : throw new ManifestError($"{at}.persists: true or false");
      });
   }

   private List<FieldAction> read_field_actions()
   {
      return records("field_actions", MAX_ACTIONS, "records",
                     ["name", "label", "requires", "target", "ask", "prompt", "script", "allow_eggs"],
                     read_field_action);
   }

   private static FieldAction read_field_action(JsonObject entry, string name, string at)
   {
      string label = BattleManifest.label_of(entry, name, at);
      object? requires = entry.get("requires");

      if (requires is not null && string.IsNullOrWhiteSpace(requires as string))
      {
         throw new ManifestError($"{at}.requires: an expression over a party member and the game state");
      }

      string target = TARGETS[0];
      string? target_name = null;

      if (entry.get("target") is object given)
      {
         JsonObject one = BattleManifest.check_keys(given, TARGETS.Skip(1), $"{at}.target");
         (target, target_name) = one.Count == 1 && one.First().Value is string { Length: > 0 } wanted
            ? (one.First().Key, wanted)
            : throw new ManifestError($"{at}.target: one of {{{string.Join(", ", TARGETS.Skip(1))}: NAME}}, or null " +
                                      "(a menu action)");
      }

      bool asks = entry.get("ask", true) is bool ask ? ask : throw new ManifestError($"{at}.ask: true or false");
      object? prompt = entry.get("prompt");

      if (prompt is not null && !is_short_text(prompt, MAX_PROMPT))
      {
         throw new ManifestError($"{at}.prompt: a question of 1 to {MAX_PROMPT} letters");
      }

      return entry.text("script") is { Length: > 0 } script
         ? new FieldAction(name, label, requires as string ?? "", target, target_name, asks,
                           prompt as string ?? $"Use {label}?", script)
         : throw new ManifestError($"{at}.script: the script it runs");
   }

   private List<StepEffect> read_step_effects()
   {
      JsonObject given = data.child("messages") ?? [];
      List<string?> messages = engine_messages.Select(
         key => optional_messages.Contains(key) && !given.ContainsKey(key) ? null : key).ToList();
      messages.AddRange(given.Keys.Where(key => !engine_messages.Contains(key) && key != "no_pp"));

      return records("step_effects", MAX_STEP_EFFECTS, "records",
                     ["name", "label", "every", "damage", "messages", "script", "allow_eggs"], (entry, name, at) =>
      {
         if (name is "member" or "outcome")
         {
            throw new ManifestError($"{at}: {JsonText.repr(name)} is taken (the implicit variable step_effect_{name} " +
                                    "is the step effects' own)");
         }

         string label = BattleManifest.label_of(entry, name, at);

         if (entry.get("every") is not long every || every is < 1 or > ushort.MaxValue)
         {
            throw new ManifestError($"{at}.every: the steps between two runs, 1 to {ushort.MaxValue}");
         }

         int damage = Array.IndexOf(damages, choice(entry, "damage", damages, damages[0], at));
         JsonObject told = BattleManifest.check_keys(entry.get("messages", new JsonObject()), step_moments,
                                                     $"{at}.messages");
         List<int> ids = step_moments.Select(moment => told.get(moment) switch
         {
            null => NO_MESSAGE,
            string key when messages.Contains(key) => messages.IndexOf(key),
            object key => throw new ManifestError($"{at}.messages.{moment}: {JsonText.repr(key)} is not one of the " +
                                                  "battle's messages"),
         }).ToList();

         return entry.get("script") is null or string { Length: > 0 }
            ? new StepEffect(name, label, (int)every, damage, ids, entry.text("script"))
            : throw new ManifestError($"{at}.script: the name of a game script (or leave it out)");
      });
   }

   private List<CombineMethod> read_methods()
   {
      return records("combine_methods", MAX_METHODS, "methods",
                     ["name", "label", "kind", "inputs", "odds", "fee", "tables", "results", "level", "moves",
                      "afterwards", "held_items", "delivery", "allow_eggs", "from_boxes", "messages", "cycle_steps",
                      "result_chooser", "lists"], read_method);
   }

   /// <summary>A number of a range, where true counts as 1 (0: it is none).</summary>
   private static long whole(object value) => value is true ? 1 : value as long? ?? 0;

   private static CombineMethod read_method(JsonObject entry, string name, string at)
   {
      BattleManifest.label_of(entry, name, at);
      bool is_immediate = choice(entry, "kind", ["nursery", "immediate"], "immediate", at) == "immediate";
      JsonObject inputs = BattleManifest.check_keys(entry.get("inputs"), ["count", "slots"], $"{at}.inputs");
      (long least, long most) = inputs.get("count", 2L) switch
      {
         long count => (count, count),
         JsonArray and [object first, object last] => (whole(first), whole(last)),
         _ => (0, 0),
      };

      if (least < 1 || least > most || most > MAX_INPUTS)
      {
         throw new ManifestError($"{at}.inputs.count: N or [min, max], 1 to {MAX_INPUTS} (the platform's " +
                                 "max_combine_inputs)");
      }

      if (inputs.array("slots") is not JsonArray slots || slots.Count != most)
      {
         throw new ManifestError($"{at}.inputs.slots: one slot per input ({most})");
      }

      HashSet<string> roles = [];

      foreach ((int i, object? slot) in slots.Index())
      {
         check_slot(slot, roles, is_immediate, $"{at}.inputs.slots[{i}]");
      }

      return new CombineMethod(name, (int)least, (int)most,
                               slots.Select(slot => ((JsonObject)slot!).ContainsKey("item")).ToList(),
                               entry.text("result_chooser") == "player", entry.get("from_boxes") is true);
   }

   private static void check_slot(object? given, HashSet<string> roles, bool is_immediate, string at)
   {
      JsonObject slot = BattleManifest.check_keys(given, ["role", "requires", "item", "quantity", "afterwards"], at);

      if (slot.text("role") is not string role || !BattleManifest.is_identifier(role) || !roles.Add(role) ||
          reserved_inputs.Contains(role))
      {
         throw new ManifestError($"{at}.role: a name of its own (a lower-case identifier; not " +
                                 $"{string.Join(", ", reserved_inputs.Order(PythonText.order))})");
      }

      object? requires = slot.get("requires");

      if (requires is not null && string.IsNullOrWhiteSpace(requires as string))
      {
         throw new ManifestError($"{at}.requires: an expression over the input's record (or leave it out)");
      }

      bool is_item = slot.ContainsKey("item");
      string[] allowed = is_item ? afterwards[..^1] : afterwards;
      choice(slot, "afterwards", allowed, afterwards[0], at);

      if (!is_item && slot.ContainsKey("quantity"))
      {
         throw new ManifestError($"{at}.quantity: only an item slot takes a quantity");
      }

      if (is_item && requires is not null)
      {
         throw new ManifestError($"{at}.requires: an item has no record (a slot's item says which items it takes)");
      }

      if (is_item && !is_immediate)
      {
         throw new ManifestError($"{at}.item: a nursery holds records only");
      }
   }

   private List<string> read_nurseries()
   {
      object? one = data.get("nursery");
      object? several = data.get("nurseries");

      if (several is null)
      {
         return one is null ? [] : ["nursery"];
      }

      if (one is not null)
      {
         throw new ManifestError($"{where}: nursery or nurseries, not both");
      }

      if (several is not JsonArray { Count: > 0 } list)
      {
         throw new ManifestError($"{where}: nurseries: a list of one or more nurseries");
      }

      List<string> found = [];

      foreach ((int i, object? entry) in list.Index())
      {
         string at = $"{where}: nurseries[{i}]";
         string name = short_name(BattleManifest.check_keys(
            entry, ["name", "slots", "method", "check", "odds_scale", "gain", "fee"], at), at);

         if (found.Contains(name))
         {
            throw new ManifestError($"{at}.name: {JsonText.repr(name)} is the name of two nurseries");
         }

         found.Add(name);
      }

      return found;
   }

   private static string short_name(JsonObject entry, string at)
   {
      return entry.text("name") is string name && name.Length <= MAX_NAME && BattleManifest.is_identifier(name)
         ? name
         : throw new ManifestError($"{at}.name: 1 to {MAX_NAME} lower-case letters, digits and _ (a letter first)");
   }

   private (List<string> lists, List<CallMethod> methods) read_calls()
   {
      if (data.get("calls") is not object given)
      {
         return ([], []);
      }

      string at = $"{where}: calls";
      JsonObject calls = BattleManifest.check_keys(given, ["lists", "methods", "scripts"], at);
      List<string> lists = named(calls, "lists", ["name", "label", "capacity", "accepts"], at)
         .Select(list => list.text("name")!).ToList();

      if (lists.Count == 0)
      {
         throw new ManifestError($"{at}.lists: a list of one or more contact lists");
      }

      List<CallMethod> methods = [];
      List<JsonObject> all = named(calls, "methods", ["name", "label", "list", "direction", "check", "requires",
                                                      "odds", "fee", "arrives", "rest", "changes"], at);

      foreach ((int i, JsonObject method) in all.Index())
      {
         string place = $"{at}.methods[{i}]";

         if (method.text("list") is not string list || !lists.Contains(list))
         {
            throw new ManifestError($"{place}.list: {JsonText.repr(method.get("list"))} is not a contact list " +
                                    $"({string.Join(", ", lists)})");
         }

         bool is_incoming = choice(method, "direction", ["outgoing", "incoming"], "outgoing", place) == "incoming";
         methods.Add(new CallMethod(method.text("name")!, is_incoming));
      }

      JsonObject scripts = BattleManifest.check_keys(calls.get("scripts", new JsonObject()), CALL_EVENTS,
                                                     $"{at}.scripts");

      foreach ((string moment, object? script) in scripts)
      {
         if (script is not string { Length: > 0 })
         {
            throw new ManifestError($"{at}.scripts.{moment}: a script name (or leave it out)");
         }
      }

      return (lists, methods);
   }

   private static List<JsonObject> named(JsonObject calls, string key, IReadOnlyList<string> keys, string at)
   {
      JsonArray list = calls.get(key, new JsonArray()) as JsonArray ??
         throw new ManifestError($"{at}.{key}: a list");
      HashSet<string> seen = [];
      List<JsonObject> found = [];

      foreach ((int i, object? given) in list.Index())
      {
         const int LONGEST_LABEL = 16;
         string place = $"{at}.{key}[{i}]";
         JsonObject entry = BattleManifest.check_keys(given, keys, place);
         string name = short_name(entry, place);

         if (!seen.Add(name))
         {
            throw new ManifestError($"{place}.name: {JsonText.repr(name)} is there twice");
         }

         BattleManifest.label_of(entry, name[..Math.Min(name.Length, LONGEST_LABEL)], place);
         found.Add(entry);
      }

      return found;
   }
}
