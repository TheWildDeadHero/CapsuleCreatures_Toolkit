using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Battles;

/// <summary>A combination method as it is written, with its inputs checked.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">Its label.</param>
/// <param name="kind">Whether it runs at once or in a nursery.</param>
/// <param name="min">The fewest inputs.</param>
/// <param name="max">The most inputs.</param>
/// <param name="roles">What the inputs are called.</param>
/// <param name="places">Each input's number among the creatures; null for an item.</param>
/// <param name="slots">The inputs as they are written.</param>
/// <param name="source">The method as it is written.</param>
internal sealed record MethodRecord(string name, string label, string kind, int min, int max,
                                    IReadOnlyList<string> roles, IReadOnlyList<int?> places,
                                    IReadOnlyList<JsonObject> slots, JsonObject source)
{
   /// <summary>The numbers of the inputs that are creatures, by what they are called.</summary>
   public OrderedDictionary<string, int> creature_places => new(
      roles.Zip(places).Where(one => one.Second is not null).Select(
         one => KeyValuePair.Create(one.First, one.Second!.Value)));
}

/// <summary>A value of a combination, a nursery or a call.</summary>
/// <param name="tree">Its formula.</param>
/// <param name="expr">The formula as it is written.</param>
/// <param name="owner">What it belongs to.</param>
/// <param name="constants">The words it can use.</param>
/// <param name="codes">How C++ reads the inputs it uses.</param>
/// <param name="reads_fields">Whether it reads a species field.</param>
internal sealed record ValueExpression(FormulaNode tree, string expr, string owner,
                                       IReadOnlyDictionary<string, long> constants,
                                       IReadOnlyDictionary<string, string> codes, bool reads_fields);

/// <summary>What an input of a method takes.</summary>
internal sealed record CombineSlot
{
   /// <summary>The number of the condition on the creature, or none.</summary>
   public int condition { get; init; } = Checks.NONE16;

   /// <summary>Whether it takes an item.</summary>
   public required bool takes_item { get; init; }

   /// <summary>Whether it takes every item.</summary>
   public bool takes_any { get; init; }

   /// <summary>The numbers of the items it takes.</summary>
   public IReadOnlyList<int> items { get; init; } = [];

   /// <summary>The number of the expression for the quantity, or none for one.</summary>
   public int quantity { get; init; } = Checks.NONE16;

   /// <summary>What becomes of the input.</summary>
   public required string afterwards { get; init; }
}

/// <summary>A table that gives a group for two groups.</summary>
/// <param name="name">Its name.</param>
/// <param name="key">What its groups are: a species field or the type.</param>
/// <param name="field">The number of the field, or none.</param>
/// <param name="first">The number of the first input.</param>
/// <param name="second">The number of the second input.</param>
/// <param name="is_symmetric">Whether the order doesn't matter.</param>
/// <param name="cells">Its cells.</param>
internal sealed record CombineTable(string name, string key, int field, int first, int second, bool is_symmetric,
                                    IReadOnlyList<(int a, int b, int value)> cells);

/// <summary>What an input has to be in a recipe.</summary>
/// <param name="kind">What is looked at.</param>
/// <param name="field">The number of the species field, or none.</param>
/// <param name="value">The value it needs.</param>
internal readonly record struct CombineMatcher(string kind, int field, int value);

/// <summary>How a species is picked out of a group.</summary>
/// <param name="condition">The number of the expression that has to hold, or none.</param>
/// <param name="order">The number of the field that orders the group, or none.</param>
/// <param name="choose">Which one is taken.</param>
/// <param name="other">Which one is taken when none fits.</param>
internal sealed record CombinePick(int condition, int order, string choose, string other);

/// <summary>A rule that gives a method's result.</summary>
internal sealed record CombineRule
{
   /// <summary>What kind of rule it is.</summary>
   public required string kind { get; init; }

   /// <summary>The number of the expression that has to hold, or none.</summary>
   public int when { get; init; } = Checks.NONE16;

   /// <summary>The number of the expression for its chance, or none.</summary>
   public int chance { get; init; } = Checks.NONE16;

   /// <summary>What the chance is out of.</summary>
   public int out_of { get; init; } = 1;

   /// <summary>The number of the expression for its weight, or none.</summary>
   public int weight { get; init; } = Checks.NONE16;

   /// <summary>What the inputs have to be.</summary>
   public IReadOnlyList<CombineMatcher> matchers { get; init; } = [];

   /// <summary>The number of the resulting species, or none.</summary>
   public int result { get; init; } = Checks.NONE16;

   /// <summary>The name of the resulting species.</summary>
   public string? result_name { get; init; }

   /// <summary>The number of the table among the method's.</summary>
   public int table { get; init; }

   /// <summary>How the table's group gives a species, or null.</summary>
   public CombinePick? pick { get; init; }

   /// <summary>The number of the expression that gives the species, or none.</summary>
   public int expression { get; init; } = Checks.NONE16;
}

/// <summary>Where the moves of a result come from.</summary>
/// <param name="kind">The source.</param>
/// <param name="limit">The most moves from it, or 0.</param>
/// <param name="is_on">Whether it is used at first.</param>
/// <param name="takes_all">Whether it takes a whole list.</param>
/// <param name="from">What the input it reads is called, or null.</param>
/// <param name="from_place">That input's number, or none.</param>
internal sealed record MoveSource(string kind, int limit, bool is_on, bool takes_all, string? from, int from_place);

/// <summary>The moves of a result.</summary>
/// <param name="sources">Where they come from.</param>
/// <param name="limit">The most moves.</param>
/// <param name="chooser">Who chooses them.</param>
/// <param name="fill">Whether free places are filled.</param>
/// <param name="push">Whether later moves push out earlier ones.</param>
internal sealed record CombineMoves(IReadOnlyList<MoveSource> sources, int limit, string chooser, bool fill, bool push);

/// <summary>A list of the inputs' records that a result takes over.</summary>
internal sealed record CombineList
{
   /// <summary>The role that holds the list.</summary>
   public required string role { get; init; }

   /// <summary>The role's number.</summary>
   public required int role_id { get; init; }

   /// <summary>The number of its elements.</summary>
   public required int count { get; init; }

   /// <summary>Whether an entry is a place, not a value.</summary>
   public required bool by_place { get; init; }

   /// <summary>The role with the amounts, or null.</summary>
   public required string? amounts { get; init; }

   /// <summary>That role's number, or none.</summary>
   public required int amounts_id { get; init; }

   /// <summary>The highest amount.</summary>
   public required long top { get; init; }

   /// <summary>The number of the input it reads, or none for all.</summary>
   public required int from_place { get; init; }

   /// <summary>The most entries.</summary>
   public required int limit { get; init; }

   /// <summary>Who chooses them.</summary>
   public required string chooser { get; init; }

   /// <summary>Whether free places are filled.</summary>
   public required bool fill { get; init; }

   /// <summary>The number of the expression for an amount, or none.</summary>
   public required int amount { get; init; }

   /// <summary>What names the entries.</summary>
   public required string name_kind { get; init; }

   /// <summary>Its own names.</summary>
   public required IReadOnlyList<string> names { get; init; }

   /// <summary>Those names' codes.</summary>
   public required IReadOnlyList<List<int>> name_codes { get; init; }
}

/// <summary>A compiled combination method.</summary>
internal sealed record CombineMethod
{
   /// <summary>The method as it is written.</summary>
   public required MethodRecord record { get; init; }

   /// <summary>Its label's codes.</summary>
   public required List<int> label { get; init; }

   /// <summary>Its inputs.</summary>
   public required IReadOnlyList<CombineSlot> slots { get; init; }

   /// <summary>What becomes of held items.</summary>
   public required string held_items { get; init; }

   /// <summary>The number of the expression for the odds, or none.</summary>
   public required int odds { get; init; }

   /// <summary>The number of the expression for the fee, or none.</summary>
   public required int fee { get; init; }

   /// <summary>The number of the expression for the level.</summary>
   public required int level { get; init; }

   /// <summary>Its tables.</summary>
   public required IReadOnlyList<CombineTable> tables { get; init; }

   /// <summary>Its rules.</summary>
   public required IReadOnlyList<CombineRule> rules { get; init; }

   /// <summary>What becomes of the inputs.</summary>
   public required string afterwards { get; init; }

   /// <summary>Who chooses among results.</summary>
   public required string result_chooser { get; init; }

   /// <summary>How the result arrives.</summary>
   public required string delivery { get; init; }

   /// <summary>The result's moves.</summary>
   public required CombineMoves moves { get; init; }

   /// <summary>The lists the result takes over.</summary>
   public required IReadOnlyList<CombineList> lists { get; init; }

   /// <summary>Its switches, a bit each.</summary>
   public required int flags { get; init; }

   /// <summary>The steps of an egg cycle, or 0.</summary>
   public required int cycle_steps { get; init; }

   /// <summary>The numbers of its messages.</summary>
   public required IReadOnlyList<int> messages { get; init; }

   /// <summary>Its name.</summary>
   public string name => record.name;

   /// <summary>Whether it makes eggs.</summary>
   public bool lays_eggs => delivery == CombineCompiler.EGG;

   /// <summary>Whether a nursery runs it.</summary>
   public bool is_nursery => record.kind == CombineCompiler.NURSERY;
}

/// <summary>The combination methods of a battle, and the values other parts add.</summary>
internal sealed class CombineInfo
{
   /// <summary>The methods.</summary>
   public IReadOnlyList<CombineMethod> methods { get; init; } = [];

   /// <summary>Every value, by number.</summary>
   public List<ValueExpression> expressions { get; } = [];

   /// <summary>The moves each species can get by combining.</summary>
   public required IReadOnlyList<List<int>> moves { get; init; }

   /// <summary>The number of each species' first stage.</summary>
   public IReadOnlyList<int> first_stages { get; set; } = [];

   /// <summary>What conditions on inputs can read; null before something needs it.</summary>
   public WhenScope? scope { get; set; }

   /// <summary>The eggs, or null.</summary>
   public EggInfo? eggs { get; set; }

   /// <summary>The switches for eggs that are traded.</summary>
   public int transfer_flags { get; set; }

   /// <summary>The nurseries.</summary>
   public IReadOnlyList<NurseryInfo> nurseries { get; set; } = [];

   /// <summary>Whether the nurseries have names of their own.</summary>
   public bool has_named_nurseries { get; set; }

   /// <summary>Whether something reads species fields.</summary>
   public bool reads_fields =>
      eggs is not null || expressions.Any(one => one.reads_fields) || methods.Any(
         one => one.tables.Any(table => table.key != CombineCompiler.TYPE) || one.rules.Any(
            rule => rule.matchers.Any(matcher => matcher.kind == "field") ||
               rule.pick is CombinePick { order: not Checks.NONE8 }));
}

/// <summary>What a structure says about eggs.</summary>
internal sealed record EggInfo
{
   /// <summary>The number of the role that marks an egg.</summary>
   public required int role { get; init; }

   /// <summary>That role's name.</summary>
   public required string role_name { get; init; }

   /// <summary>The number of the role that counts steps.</summary>
   public required int counter { get; init; }

   /// <summary>That role's name.</summary>
   public required string counter_name { get; init; }

   /// <summary>Its highest value.</summary>
   public required long counter_max { get; init; }

   /// <summary>The number of the species field with the cycles.</summary>
   public required int cycles_field { get; init; }

   /// <summary>That field's name.</summary>
   public required string cycles_name { get; init; }

   /// <summary>The number of the step effect that counts.</summary>
   public required int step_effect { get; init; }

   /// <summary>The script that runs at the hatching, or null.</summary>
   public required string? hatch_script { get; init; }

   /// <summary>An egg's name.</summary>
   public required List<int> name { get; init; }

   /// <summary>Its picture.</summary>
   public required uint sprite { get; init; }

   /// <summary>The number of the species field with the picture, or none.</summary>
   public required int sprite_field { get; init; }

   /// <summary>Where eggs count as creatures, a bit each.</summary>
   public required int flags { get; init; }

   /// <summary>The field actions eggs can do, a bit each.</summary>
   public required uint field_actions { get; init; }

   /// <summary>The step effects that reach eggs, a bit each.</summary>
   public required uint step_effects { get; init; }
}

/// <summary>A nursery.</summary>
/// <param name="name">Its name.</param>
/// <param name="key">Its number in saves.</param>
/// <param name="slots">Its places.</param>
/// <param name="method">The number of the method it runs.</param>
/// <param name="method_name">That method's name.</param>
/// <param name="check">The number of the step effect that checks it.</param>
/// <param name="odds_scale">What the odds are out of.</param>
/// <param name="gains">Whether creatures gain levels.</param>
/// <param name="charges">Whether it takes a fee.</param>
/// <param name="gain">The number of the expression for the gain, or none for the pipeline.</param>
/// <param name="fee">The number of the expression for the fee, or none for the pipeline.</param>
internal sealed record NurseryInfo(string name, uint key, int slots, int method, string method_name, int check,
                                   int odds_scale, bool gains, bool charges, int gain, int fee)
{
   /// <summary>Its switches, a bit each.</summary>
   public int flags => (gains ? 1 : 0) | (charges ? 2 : 0);
}
