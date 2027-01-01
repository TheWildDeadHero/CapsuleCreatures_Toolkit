using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A list of contacts.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">Its label.</param>
/// <param name="label_codes">The label's codes.</param>
/// <param name="key">Its number in saves.</param>
/// <param name="first">The number of its first contact.</param>
/// <param name="capacity">The most contacts.</param>
/// <param name="accepts">The number of the value that has to hold, or none.</param>
internal sealed record ContactList(string name, string label, List<int> label_codes, uint key, int first, int capacity,
                                   int accepts);

/// <summary>A value a call writes into a contact's record.</summary>
/// <param name="role">The number of the role.</param>
/// <param name="role_name">Its name.</param>
/// <param name="top">Its highest value.</param>
/// <param name="value">The number of the value.</param>
internal sealed record CallChange(int role, string role_name, long top, int value);

/// <summary>A way to call contacts.</summary>
internal sealed record CallMethod
{
   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>Its label's codes.</summary>
   public required List<int> label { get; init; }

   /// <summary>Its number in saves.</summary>
   public required uint key { get; init; }

   /// <summary>The number of its list.</summary>
   public required int list { get; init; }

   /// <summary>Whether contacts call.</summary>
   public required bool is_incoming { get; init; }

   /// <summary>The number of the step effect that checks it, or none.</summary>
   public required int check { get; init; }

   /// <summary>The number of the value that has to hold, or none.</summary>
   public required int requires { get; init; }

   /// <summary>The number of the value for the odds, or none.</summary>
   public required int odds { get; init; }

   /// <summary>What the odds are out of.</summary>
   public required int out_of { get; init; }

   /// <summary>The number of the value for the fee, or none.</summary>
   public required int fee { get; init; }

   /// <summary>The number of the value for the steps until the contact comes, or none.</summary>
   public required int after { get; init; }

   /// <summary>The number of the value for the odds that it comes, or none.</summary>
   public required int arrive_odds { get; init; }

   /// <summary>What those are out of.</summary>
   public required int arrive_out_of { get; init; }

   /// <summary>The number of the value for the steps between calls, or none.</summary>
   public required int rest { get; init; }

   /// <summary>The changes of each moment.</summary>
   public required IReadOnlyList<List<CallChange>> changes { get; init; }

   /// <summary>Whether the contact comes.</summary>
   public required bool arrives { get; init; }
}

/// <summary>The contacts and calls of a battle.</summary>
/// <param name="lists">The lists.</param>
/// <param name="methods">The methods.</param>
/// <param name="scripts">The scripts by event.</param>
/// <param name="contacts">The number of contacts.</param>
/// <param name="record_bytes">The bytes of a record.</param>
internal sealed record CallInfo(IReadOnlyList<ContactList> lists, IReadOnlyList<CallMethod> methods, JsonObject scripts,
                                int contacts, int record_bytes);

/// <summary>What a structure says about calls, before the battle is known.</summary>
/// <param name="lists">The lists as they are written.</param>
/// <param name="methods">The methods as they are written.</param>
/// <param name="scripts">The scripts by event.</param>
internal sealed record CallSection(IReadOnlyList<JsonObject> lists, IReadOnlyList<JsonObject> methods,
                                   JsonObject scripts)
{
   /// <summary>The number of a method's list.</summary>
   public int list_of(JsonObject method) => lists.Index().First(one =>
                                                                one.Item.text("name") == method.text("list")).Index;
}

/// <summary>Compiles contacts and calls.</summary>
internal sealed class CallCompiler
{
   /// <summary>The key of the calls.</summary>
   public const string KEY = "calls";

   /// <summary>The key of the lists.</summary>
   public const string LISTS = "lists";

   /// <summary>The key of the methods.</summary>
   public const string METHODS = "methods";

   /// <summary>The key of the scripts.</summary>
   public const string SCRIPTS = "scripts";

   /// <summary>A call from a contact.</summary>
   public const string INCOMING = "incoming";

   /// <summary>The most contacts of a list.</summary>
   public const int MAX_CAPACITY = 254;

   /// <summary>The most letters of a name.</summary>
   public const int MAX_NAME = 24;

   private const string LABEL = "label";
   private const string VALUE = "value";
   private const string CHECK = "check";
   private const string FEE = "fee";
   private const string ODDS = "odds";
   private const string CALLS = "calls";
   public const int DEFAULT_OUT_OF = 100;

   /// <summary>Who calls.</summary>
   public static readonly IReadOnlyList<string> DIRECTIONS = ["outgoing", INCOMING];

   /// <summary>The moments that change a contact.</summary>
   public static readonly IReadOnlyList<string> MOMENTS = ["answered", "unanswered", "arrived", "lost"];

   /// <summary>The events that run scripts.</summary>
   public static readonly IReadOnlyList<string> EVENTS = ["ring", "arrive", "lose"];

   /// <summary>What the creatures of a call are called.</summary>
   public static readonly IReadOnlyList<string> RECORDS = ["callee", "caller"];

   /// <summary>What a call has besides the creatures.</summary>
   public static readonly IReadOnlyList<string> PARTS = [CALLS, "contacts", "alike", "coming"];

   private static readonly HashSet<string> section_keys = [LISTS, METHODS, SCRIPTS];
   private static readonly HashSet<string> list_keys = ["name", LABEL, "capacity", "accepts"];
   private static readonly HashSet<string> odds_keys = [VALUE, "out_of"];
   private static readonly HashSet<string> fee_keys = [VALUE];
   private static readonly HashSet<string> arrives_keys = ["after", ODDS];
   private static readonly HashSet<string> moment_keys = MOMENTS.ToHashSet();
   private static readonly HashSet<string> change_keys = ["role", VALUE];
   private static readonly HashSet<string> event_keys = EVENTS.ToHashSet();

   private static readonly HashSet<string> method_keys =
      ["name", LABEL, "list", "direction", CHECK, "requires", ODDS, FEE, "arrives", "rest", "changes"];

   private readonly BattleInfo battle;
   private readonly ValueCompiler values;
   private readonly BattleTexts texts;

   private CallCompiler(BattleInfo battle, ValueCompiler values, BattleTexts texts)
   {
      this.battle = battle;
      this.values = values;
      this.texts = texts;
   }

   /// <summary>The expressions of the calls, checked or not.</summary>
   public static List<string> expression_texts(JsonObject manifest)
   {
      object? source = manifest.get(KEY);
      List<object?> found = MethodRecords.rows(MethodRecords.part(source, LISTS)).Select(
         list => MethodRecords.part(list, "accepts")).ToList();

      foreach (object? method in MethodRecords.rows(MethodRecords.part(source, METHODS)))
      {
         object? part(string key) => MethodRecords.part(method, key);
         object? arrives = part("arrives");
         found.AddRange([
            part("requires"), MethodRecords.part(part(ODDS), VALUE), MethodRecords.part(part(FEE), VALUE),
            MethodRecords.part(arrives, "after"), MethodRecords.part(MethodRecords.part(arrives, ODDS), VALUE),
            part("rest"),
         ]);
         found.AddRange(MOMENTS.SelectMany(moment => MethodRecords.rows(MethodRecords.part(part("changes"), moment)))
                               .Select(change => MethodRecords.part(change, VALUE)));
      }

      return found.OfType<string>().ToList();
   }

   /// <summary>Checks the names of the lists, methods and scripts.</summary>
   public static CallSection? read(JsonObject manifest, string where)
   {
      if (manifest.get(KEY) is not object value)
      {
         return null;
      }

      string place = $"{where}: {KEY}";
      JsonObject given = check_keys(value, section_keys, place);
      List<JsonObject> lists = named(given, LISTS, list_keys, place);

      if (lists.Count == 0)
      {
         throw new ManifestError($"{place}.{LISTS}: a list of one or more contact lists");
      }

      List<JsonObject> methods = named(given, METHODS, method_keys, place);
      List<string> names = lists.Select(list => list.text("name")!).ToList();

      foreach ((int i, JsonObject method) in methods.Index())
      {
         string at = $"{place}.{METHODS}[{i}]";

         if (position(names, method.get("list")) < 0)
         {
            throw new ManifestError($"{at}.list: {quote(method.get("list"))} is not a contact list " +
                                    $"({string.Join(", ", names)})");
         }

         one_of(method.get("direction", DIRECTIONS[0]), DIRECTIONS, $"{at}.direction");
      }

      JsonObject scripts = check_keys(given.get(SCRIPTS, new JsonObject()), event_keys, $"{place}.{SCRIPTS}");

      foreach ((string moment, _) in scripts.Where(one => one.Value is not string { Length: > 0 }))
      {
         throw new ManifestError($"{place}.{SCRIPTS}.{moment}: a script name (or leave it out)");
      }

      return new CallSection(lists, methods, scripts);
   }

   private static List<JsonObject> named(JsonObject from, string key, IReadOnlySet<string> keys, string where)
   {
      if (from.get(key, new JsonArray()) is not JsonArray entries)
      {
         throw new ManifestError($"{where}.{key}: a list");
      }

      HashSet<string> names = [];

      foreach ((int i, object? one) in entries.Index())
      {
         string place = $"{where}.{key}[{i}]";
         JsonObject entry = check_keys(one, keys, place);

         if (!is_identifier(entry.get("name")) || entry.text("name")!.Length > MAX_NAME)
         {
            throw new ManifestError($"{place}.name: 1 to {MAX_NAME} lower-case letters, digits and _ (a letter first)");
         }

         if (!names.Add(entry.text("name")!))
         {
            throw new ManifestError($"{place}.name: {quote(entry.text("name"))} is there twice");
         }

         label_of(entry, place);
      }

      return entries.objects().ToList();
   }

   private static string label_of(JsonObject entry, string place)
   {
      string name = entry.text("name")!;
      return FieldCompiler.label_of(entry, name[..Math.Min(name.Length, FieldCompiler.MAX_LABEL)], place);
   }

   /// <summary>Compiles the calls.</summary>
   public static CallInfo? compile(BattleInfo battle, JsonObject manifest, PlatformLimits limits, BattleTexts texts)
   {
      if (read(manifest, battle.structure_name) is not CallSection section)
      {
         return null;
      }

      string place = $"{battle.structure_name}: {KEY}";
      check_count(section.lists.Count, limits.max_call_lists, $"{place}.{LISTS}");
      check_count(section.methods.Count, limits.max_call_methods, $"{place}.{METHODS}");
      CombineInfo combine = battle.combine;

      if (combine.scope is null)
      {
         combine.scope = CombineCompiler.record_scope(battle);
         combine.first_stages = CombineCompiler.first_stages(battle);
      }

      ValueScope scope = new(battle, RECORDS, [0, 1], 1, combine.scope, place);
      long[] tops = [U16_MAX, MAX_CAPACITY, MAX_CAPACITY, MAX_CAPACITY];

      foreach ((string part, long top) in PARTS.Zip(tops))
      {
         scope.add(part, new Bounds(0, top),
                   part == CALLS ? "in.call.calls" : $"call::list_part(in, " +
                                                     $"call::ListPart::{RulesetWriter.camel(part)})");
      }

      CallCompiler compiler = new(battle, new ValueCompiler(combine.expressions, scope), texts);
      return compiler.compile(section, limits, place);
   }

   private static void check_count(int count, int most, string place)
   {
      if (count > most)
      {
         throw new ManifestError($"{place}: {count} (at most {most} on this platform)");
      }
   }

   private CallInfo compile(CallSection section, PlatformLimits limits, string place)
   {
      List<ContactList> lists = [];
      int first = 0;

      foreach ((int i, JsonObject entry) in section.lists.Index())
      {
         string at = $"{place}.{LISTS}[{i}]";
         string name = entry.text("name")!;
         int capacity = integer(entry.get("capacity"), 1, MAX_CAPACITY, $"{at}.capacity");
         string label = label_of(entry, at);
         lists.Add(new ContactList(name, label, texts.text(label, $"{at}.label"),
                                   LayoutCompiler.name_hash("call_list:" + name), first, capacity,
                                   value(entry.get("accepts"), $"{name} accepts", $"{at}.accepts")));
         first += capacity;
      }

      if (first > limits.max_contacts)
      {
         throw new ManifestError($"{place}.{LISTS}: {first} contacts in all (at most {limits.max_contacts} on this " +
                                 "platform)");
      }

      List<CallMethod> methods = section.methods.Select(
         (method, i) => compile_method(method, section.list_of(method), $"{place}.{METHODS}[{i}]")).ToList();
      check_keys_differ(lists.Select(list => list.key), $"{place}.{LISTS}");
      check_keys_differ(methods.Select(method => method.key), $"{place}.{METHODS}");
      return new CallInfo(lists, methods, section.scripts, first, battle.layout.bytes);
   }

   private static void check_keys_differ(IEnumerable<uint> keys, string place)
   {
      List<uint> all = keys.ToList();

      if (all.Distinct().Count() != all.Count)
      {
         throw new ManifestError($"{place}: two names have the same save key; rename one");
      }
   }

   private int value(object? given, string owner, string place)
   {
      return given is null ? NONE16
         : values.compile(given is long or System.Numerics.BigInteger ? given.ToString() : given, ValueKind.Call, owner,
                          place);
   }

   private int needed(object? given, string owner, string place)
   {
      return given is null
         ? throw new ManifestError($"{place}: an expression (the ruleset language) or a number")
         : value(given, owner, place);
   }

   private (int number, int out_of) odds(object? value, string owner, string place)
   {
      if (value is null)
      {
         return (NONE16, DEFAULT_OUT_OF);
      }

      JsonObject given = check_keys(value, odds_keys, place);
      int number = needed(given.get(VALUE), owner, $"{place}.value");
      return (number, integer(given.get("out_of", (long)DEFAULT_OUT_OF), 1, U16_MAX, $"{place}.out_of"));
   }

   private List<List<CallChange>> changes(object? value, string owner, string place)
   {
      JsonObject given = check_keys(value ?? new JsonObject(), moment_keys, place);
      List<List<CallChange>> found = [];

      foreach (string moment in MOMENTS)
      {
         string at = $"{place}.{moment}";

         if (given.get(moment, new JsonArray()) is not JsonArray rows)
         {
            throw new ManifestError($"{at}: a list of changes");
         }

         found.Add(rows.Select((row, i) =>
         {
            JsonObject change = check_keys(row, change_keys, $"{at}[{i}]");
            (int role, long top) = NurseryCompiler.single_role(battle.layout, change.get("role"), $"{at}[{i}].role");
            string name = change.text("role")!;
            return new CallChange(role, name, top,
                                  needed(change.get(VALUE), $"{owner} {moment} {name}", $"{at}[{i}].value"));
         }).ToList());
      }

      return found;
   }

   private CallMethod compile_method(JsonObject given, int list, string place)
   {
      string name = given.text("name")!;
      bool is_incoming = given.text("direction") == INCOMING;
      int check = check_of(given, is_incoming, place);
      int fee = given.get(FEE) is object own_fee
         ? needed(check_keys(own_fee, fee_keys, $"{place}.fee").get(VALUE), $"{name} fee", $"{place}.fee.value")
         : NONE16;
      (int odds_number, int out_of) = odds(given.get(ODDS), $"{name} odds", $"{place}.odds");
      object? arrives = given.get("arrives");
      (int after, int arrive_odds, int arrive_out_of) = (NONE16, NONE16, DEFAULT_OUT_OF);

      if (arrives is not null)
      {
         JsonObject own = check_keys(arrives, arrives_keys, $"{place}.arrives");
         after = value(own.get("after"), $"{name} arrives after", $"{place}.arrives.after");
         (arrive_odds, arrive_out_of) = odds(own.get(ODDS), $"{name} arrives odds", $"{place}.arrives.odds");
      }

      List<List<CallChange>> made = changes(given.get("changes"), name, $"{place}.changes");

      if (arrives is null && made.Skip(position(MOMENTS, "arrived")).Any(rows => rows.Count > 0))
      {
         throw new ManifestError($"{place}.changes: arrived and lost need the method's arrives");
      }

      List<int> label = texts.text(label_of(given, place), $"{place}.label");
      return new CallMethod
      {
         name = name, label = label, key = LayoutCompiler.name_hash("call_method:" + name), list = list,
         is_incoming = is_incoming, check = check,
         requires = value(given.get("requires"), $"{name} requires", $"{place}.requires"), odds = odds_number,
         out_of = out_of, fee = fee, after = after, arrive_odds = arrive_odds, arrive_out_of = arrive_out_of,
         rest = value(given.get("rest"), $"{name} rest", $"{place}.rest"), changes = made,
         arrives = arrives is not null,
      };
   }

   private int check_of(JsonObject given, bool is_incoming, string place)
   {
      if (!is_incoming)
      {
         return given.get(CHECK) is null
            ? NONE8
            : throw new ManifestError($"{place}.check: only an incoming call is checked by a step effect");
      }

      int check = NurseryCompiler.step_number(battle.step_effects, given.get(CHECK), $"{place}.check");
      return given.get(FEE) is null
         ? check
         : throw new ManifestError($"{place}.fee: only an outgoing call has a fee");
   }

   /// <summary>The calls as C++.</summary>
   public static List<string> write(CallInfo? calls)
   {
      if (calls is null)
      {
         return [];
      }

      int count = calls.methods.Count;
      List<string> changes = (from method in calls.methods
                              from moment in method.changes.Zip(MOMENTS)
                              from one in moment.First
                              select $"    {{0x{one.top:X8}u, 0x{one.value:X4}, 0x{one.role:X2}, 0}},   " +
                                 $"// {method.name} {moment.Second}: {one.role_name}").ToList();
      return
      [
         "", "namespace capsule::call {", "", "namespace {", "",
         .. calls.lists.Select((one, i) => InventoryWriter.codes($"kListLabel{i}", one.label_codes)),
         .. calls.methods.Select((one, i) => InventoryWriter.codes($"kMethodLabel{i}", one.label)),
         "const ListData kLists[] = {",
         .. calls.lists.Select((one, i) => $"    {{kListLabel{i}, 0x{one.key:X8}u, 0x{one.accepts:X4}, {one.first}, " +
                                  $"{one.capacity}, {{0, 0, 0}}}},   // {one.name}"),
         "};", .. table("const ChangeData kChanges[] = {", changes),
         .. table("const MethodData kMethods[] = {", method_rows(calls.methods)),
         $"CAPSULE_EWRAM_BSS uint8_t g_records[{calls.contacts} * {calls.record_bytes}];",
         $"CAPSULE_EWRAM_BSS ContactInfo g_info[{calls.contacts}];",
         $"CAPSULE_EWRAM_BSS uint8_t g_counts[{calls.lists.Count}];", "CAPSULE_EWRAM_BSS Ringing g_ringing;", "",
         "} // namespace", "",
         $"static_assert({calls.lists.Count} <= kMaxLists && {count} <= kMaxMethods && {calls.contacts} <= " +
         $"kMaxContacts,",
         "              \"more contact lists, call methods or contacts than the engine holds\");",
         "const CallData kCalls = {",
         $"    kLists, {(count > 0 ? "kMethods" : "nullptr")}, {(changes.Count > 0 ? "kChanges" : "nullptr")}, " +
         $"g_records, g_info, g_counts, &g_ringing, {calls.contacts}, {calls.lists.Count}, {count}",
         "};", "", "} // namespace capsule::call", "",
      ];
   }

   private static List<string> table(string head, List<string> rows) => rows.Count > 0 ? [head, .. rows, "};"] : [];

   private static List<string> method_rows(IReadOnlyList<CallMethod> methods)
   {
      List<string> rows = [];
      int at = 0;

      foreach ((int i, CallMethod one) in methods.Index())
      {
         int first = at;
         List<int> ends = one.changes.Select(changes => at += changes.Count).ToList();
         rows.Add($"    {{kMethodLabel{i}, 0x{one.key:X8}u, 0x{one.requires:X4}, 0x{one.odds:X4}, {one.out_of}, " +
                  $"0x{one.fee:X4}, 0x{one.after:X4}, 0x{one.arrive_odds:X4}, {one.arrive_out_of}, 0x{one.rest:X4}, " +
                  $"{first}, {{{string.Join(", ", ends)}}}, {one.list}, " +
                  $"static_cast<Direction>({(one.is_incoming ? 1 : 0)}), 0x{one.check:X2}, {(one.arrives ? 1 : 0)}, " +
                  $"{{0, 0}}}},   // {one.name}");
      }

      return rows;
   }

   /// <summary>The names' numbers.</summary>
   public static List<string> write_ids(CallInfo? calls)
   {
      return calls is null
         ? []
         :
         [
            .. calls.lists.Select((one, i) => $"inline constexpr uint8_t CALL_LIST_{ident(one.name)} = {i};   " +
                                     $"///< Contact list {one.name} ({one.capacity} contacts)."),
            $"inline constexpr int NUM_CALL_LISTS = {calls.lists.Count};",
            .. calls.methods.Select((one, i) => $"inline constexpr uint8_t CALL_METHOD_{ident(one.name)} = {i};   " +
                                       $"///< Call method {one.name}."),
            $"inline constexpr int NUM_CALL_METHODS = {calls.methods.Count};", "",
         ];
   }
}
