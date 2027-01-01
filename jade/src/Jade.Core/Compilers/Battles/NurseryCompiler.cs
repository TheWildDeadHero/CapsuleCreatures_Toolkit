using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Compiles eggs and nurseries.</summary>
/// <param name="battle">The battle so far.</param>
/// <param name="manifest">Its manifest.</param>
internal sealed class NurseryCompiler(BattleInfo battle, JsonObject manifest)
{
   /// <summary>The key of the eggs.</summary>
   public const string EGGS = "eggs";

   /// <summary>The key of a single nursery.</summary>
   public const string NURSERY = "nursery";

   /// <summary>The key of several nurseries.</summary>
   public const string NURSERIES = "nurseries";

   /// <summary>The key for traded eggs.</summary>
   public const string TRANSFER_EGGS = "transfer_eggs";

   /// <summary>What the creature in a nursery is called.</summary>
   public const string STAY = "held";

   /// <summary>The variable that tells the hatch script the egg's place.</summary>
   public const string EGG_MEMBER = "egg_member";

   /// <summary>The most letters of a nursery's name.</summary>
   public const int MAX_NAME = 24;

   private const string ALLOW_EGGS = "allow_eggs";
   private const string VALUE = "value";
   private const string METHOD = "method";
   private const string SLOTS = "slots";
   public const string DEFAULT_EGG_NAME = "Egg";
   public const int MAX_EGG_NAME = 10;
   public const int DEFAULT_ODDS_SCALE = 100;
   /// <summary>The switch that lets eggs of other games hatch.</summary>
   public const int TRANSFER_HATCH = 16;

   /// <summary>What happens to traded eggs.</summary>
   public static readonly IReadOnlyList<string> TRANSFER_RULES = ["refuse", "hatch"];

   /// <summary>What a stay has besides the creature.</summary>
   public static readonly IReadOnlyList<string> STAY_PARTS = ["level", "levels_gained", "count", "slot"];

   private static readonly HashSet<string> value_keys = [VALUE];

   private static readonly HashSet<string> egg_keys =
      ["role", "counter", "cycles_field", "step_effect", "hatch_script", "name", "sprite", "sprite_field"];

   private static readonly HashSet<string> nursery_keys = [SLOTS, METHOD, "check", "odds_scale", "gain", "fee"];
   private static readonly HashSet<string> nurseries_keys = [.. nursery_keys, "name"];

   private readonly string where = battle.structure_name;

   /// <summary>A stored role of one element the project made up: its number and highest value.</summary>
   public static (int id, long top) single_role(RecordLayout layout, object? name, string where)
   {
      if (name is not string text || layout.custom.All(role => role.name != text))
      {
         throw new ManifestError($"{where}: {quote(name)} is not a stored custom role of the layout");
      }

      RoleShape shape = layout.find(text)!.Value;
      return shape.count == 1
         ? (shape.id, layout.highest_value(text))
         : throw new ManifestError($"{where}: {quote(name)} must be a custom role of one element");
   }

   /// <summary>The number of a step effect.</summary>
   public static int step_number(IReadOnlyList<StepEffect> steps, object? name, string where)
   {
      return number_of(steps.Select(step => step.name).ToList(), name, "step effect", where);
   }

   private static int number_of(IReadOnlyList<string> names, object? name, string what, string where)
   {
      int index = position(names, name);
      return index >= 0 ? index
         : throw new ManifestError($"{where}: {quote(name)} is not a {what} ({listed(names, "none declared")})");
   }

   private int field_number(object? name, string place)
   {
      return number_of(battle.species_fields.Select(field => field.name).ToList(), name, "species field", place);
   }

   /// <summary>Compiles the eggs.</summary>
   public EggInfo? compile_eggs(BattleTexts texts)
   {
      List<CombineMethod> laying = battle.combine.methods.Where(method => method.lays_eggs).ToList();

      if (manifest.get(EGGS) is not object given)
      {
         return laying.Count == 0
            ? null
            : throw new ManifestError($"{where}: combine_methods {quote(laying[0].name)} delivers eggs: the " +
                                      $"structure " +
                                      $"needs its {EGGS} section");
      }

      string place = $"{where}: {EGGS}";
      JsonObject eggs = check_keys(given, egg_keys, place);
      (int role, _) = single_role(battle.layout, eggs.get("role"), $"{place}.role");
      (int counter, long top) = single_role(battle.layout, eggs.get("counter"), $"{place}.counter");

      if (eggs.text("role") == eggs.text("counter"))
      {
         throw new ManifestError($"{place}: role and counter must be two roles");
      }

      int cycles = field_number(eggs.get("cycles_field"), $"{place}.cycles_field");
      int step = step_number(battle.step_effects, eggs.get("step_effect"), $"{place}.step_effect");
      string cycles_name = battle.species_fields[cycles].name;
      check_counter(laying, battle.species.Select(one => (long)one.fields[cycles_name]).DefaultIfEmpty(0).Max(),
                    eggs.get("counter"), top, place);

      if (eggs.get("hatch_script") is not (null or string))
      {
         throw new ManifestError($"{place}.hatch_script: a script name (or leave it out)");
      }

      if (eggs.get("name", DEFAULT_EGG_NAME) is not string name || length(name) is < 1 or > MAX_EGG_NAME)
      {
         throw new ManifestError($"{place}.name: 1 to {MAX_EGG_NAME} letters");
      }

      if (eggs.get("sprite") is not (null or string { Length: > 0 }))
      {
         throw new ManifestError($"{place}.sprite: an asset name (or leave it out)");
      }

      int sprite_field = eggs.get("sprite_field") is object field
         ? field_number(field, $"{place}.sprite_field")
         : NONE8;
      int flags = egg_flags();
      return new EggInfo
      {
         role = role, role_name = eggs.text("role")!, counter = counter, counter_name = eggs.text("counter")!,
         counter_max = top, cycles_field = cycles, cycles_name = cycles_name, step_effect = step,
         hatch_script = eggs.text("hatch_script"), sprite_field = sprite_field, flags = flags,
         field_actions = allowed(FieldCompiler.ACTIONS), step_effects = allowed(FieldCompiler.STEPS),
         name = texts.text(name, $"{place}.name"),
         sprite = eggs.text("sprite") is string sprite ? asset_key(sprite, $"{place}.sprite") : 0,
      };
   }

   private static void check_counter(List<CombineMethod> laying, long most, object? counter, long top, string place)
   {
      if (laying.Find(method => most * method.cycle_steps > top) is CombineMethod method)
      {
         throw new ManifestError($"{place}.counter: {quote(counter)} holds up to {top}; {quote(method.name)} seeds " +
                                 $"up " +
                                 $"to {most} x {method.cycle_steps} = {most * method.cycle_steps} steps");
      }
   }

   private int egg_flags()
   {
      int flags = 0;

      foreach ((int i, string key) in new[] { "rules", "recruit", "lead", "transformation" }.Index())
      {
         if (allows_eggs(manifest.get(key), $"{where}: {key}"))
         {
            flags |= 1 << i;
         }
      }

      return flags | transfer_flags();
   }

   private static bool allows_eggs(object? value, string place)
   {
      return flag(is_true(value) ? (JsonObject)value! : [], ALLOW_EGGS, false, place);
   }

   private uint allowed(string key)
   {
      uint bits = 0;

      foreach ((int i, object? entry) in (manifest.array(key) ?? []).Index())
      {
         bits |= entry is JsonObject && allows_eggs(entry, $"{where}: {key}[{i}]") ? 1U << i : 0;
      }

      return bits;
   }

   /// <summary>The switches for traded eggs.</summary>
   public int transfer_flags()
   {
      string rule = one_of(manifest.get(TRANSFER_EGGS, TRANSFER_RULES[0]), TRANSFER_RULES, $"{where}: {TRANSFER_EGGS}");
      return rule == TRANSFER_RULES[1] ? TRANSFER_HATCH : 0;
   }

   /// <summary>Checks that no other role takes the place of the egg role in trades.</summary>
   public void check_egg_key(EggInfo? eggs)
   {
      if (eggs is not null && battle.layout.custom.FirstOrDefault(
             role => role.name != eggs.role_name && role.name == TransferTable.EGG_ROLE) is CustomRole other)
      {
         throw new ManifestError($"{where}: monster_layout: the custom role {quote(other.name)} has the egg role's " +
                                 $"transfer key (the name {quote(TransferTable.EGG_ROLE)}); rename it or make it the " +
                                 $"egg " +
                                 "role");
      }
   }

   private List<(string name, JsonObject source, string place)> sources()
   {
      object? one = manifest.get(NURSERY);
      object? several = manifest.get(NURSERIES);

      if (several is null)
      {
         return one is null ? [] : [(NURSERY, one as JsonObject ?? [], $"{where}: {NURSERY}")];
      }

      if (one is not null)
      {
         throw new ManifestError($"{where}: {NURSERY} or {NURSERIES}, not both");
      }

      if (several is not JsonArray { Count: > 0 } given)
      {
         throw new ManifestError($"{where}: {NURSERIES}: a list of one or more nurseries");
      }

      List<(string name, JsonObject source, string place)> found = [];

      foreach ((int i, object? entry) in given.Index())
      {
         string place = $"{where}: {NURSERIES}[{i}]";
         JsonObject source = check_keys(entry, nurseries_keys, place);

         if (!is_identifier(source.get("name")) || source.text("name")!.Length > MAX_NAME)
         {
            throw new ManifestError($"{place}.name: 1 to {MAX_NAME} lower-case letters, digits and _ (a letter first)");
         }

         string name = source.text("name")!;
         found.Add(found.All(before => before.name != name)
                      ? (name, source, place)
                      : throw new ManifestError($"{place}.name: {quote(name)} is the name of two nurseries"));
      }

      return found;
   }

   /// <summary>The expressions of the nurseries, checked or not.</summary>
   public static List<string> expression_texts(JsonObject manifest)
   {
      return MethodRecords.rows(manifest.get(NURSERIES)).Prepend(manifest.get(NURSERY)).SelectMany(
         source => new[] { "gain", "fee" }.Select(key => MethodRecords.part(MethodRecords.part(source, key), VALUE)))
                          .OfType<string>().ToList();
   }

   /// <summary>Compiles the nurseries.</summary>
   /// <param name="limits">The platform's limits.</param>
   public List<NurseryInfo> compile(PlatformLimits limits)
   {
      List<(string name, JsonObject source, string place)> given = sources();

      if (given.Count > limits.max_nurseries)
      {
         throw new ManifestError($"{where}: {NURSERIES}: {given.Count} nurseries (at most {limits.max_nurseries} on " +
                                 "this platform)");
      }

      List<NurseryInfo> found = [];

      foreach ((string name, JsonObject source, string place) in given)
      {
         NurseryInfo one = compile(name, source, limits, place);
         found.Add(found.All(before => before.key != one.key)
                      ? one
                      : throw new ManifestError($"{place}.name: {quote(name)} has another nursery's save key; rename " +
                                                "one"));
      }

      return found;
   }

   private NurseryInfo compile(string name, JsonObject source, PlatformLimits limits, string place)
   {
      object? given = manifest.ContainsKey(NURSERIES) ? source : manifest.get(NURSERY);
      check_keys(given, manifest.ContainsKey(NURSERIES) ? nurseries_keys : nursery_keys, place);
      IReadOnlyList<CombineMethod> methods = battle.combine.methods;
      int method = position(methods.Select(one => one.name).ToList(), source.get(METHOD));

      if (method < 0 || !methods[method].is_nursery)
      {
         throw new ManifestError($"{place}.method: a combination method of kind {quote(CombineCompiler.NURSERY)} " +
                                 $"({listed(methods.Where(one => one.is_nursery).Select(one => one.name),
                                            "none declared")})");
      }

      MethodRecord record = methods[method].record;
      int slots = integer(source.get(SLOTS, (long)record.max), record.min, limits.max_nursery_slots, $"{place}.slots");

      if (slots < record.max)
      {
         throw new ManifestError($"{place}.slots: {slots} slots; {quote(record.name)} takes up to {record.max} inputs");
      }

      int check = step_number(battle.step_effects, source.get("check"), $"{place}.check");
      int scale = integer(source.get("odds_scale", (long)DEFAULT_ODDS_SCALE), 1, U16_MAX, $"{place}.odds_scale");
      (bool gains, int gain) = compile_value(source, "gain", limits, name, place);
      (bool charges, int fee) = compile_value(source, "fee", limits, name, place);
      return new NurseryInfo(name, LayoutCompiler.name_hash("nursery:" + name), slots, method, record.name, check,
                             scale,
                             gains, charges, gain, fee);
   }

   private (bool is_on, int number) compile_value(JsonObject source, string key, PlatformLimits limits, string owner,
                                                  string place)
   {
      if (source.get(key, false) is not JsonObject given)
      {
         return (flag(source, key, false, place), NONE16);
      }

      check_keys(given, value_keys, $"{place}.{key}");
      ValueScope scope = new(battle, [STAY], [0], 1, battle.combine.scope!, where);
      Bounds level = new(0, battle.rules.level_max);
      Bounds[] ranges = [level, level, new(1, limits.max_nursery_slots), new(0, limits.max_nursery_slots - 1)];

      foreach ((string part, Bounds range) in STAY_PARTS.Zip(ranges))
      {
         scope.replace(part, range, $"in.stay.{part}");
      }

      return (true, new ValueCompiler(battle.combine.expressions, scope).compile(
                 given.get(VALUE), ValueKind.Stay, $"{owner} {key}", $"{place}.{key}.value"));
   }

   /// <summary>Checks that a nursery runs each nursery method.</summary>
   public void check_methods()
   {
      if (battle.combine.methods.FirstOrDefault(method => method.is_nursery && battle.combine.nurseries.All(
             one => one.method_name != method.name)) is CombineMethod idle)
      {
         throw new ManifestError($"{where}: combine_methods {quote(idle.name)} is a nursery method: the structure's " +
                                 $"{NURSERY} must run it (or one of its {NURSERIES})");
      }
   }
}
