using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

/// <summary>The code of a handler or a sub.</summary>
internal sealed class EffectProgram
{
   /// <summary>The flag of a program that can pause.</summary>
   public const int YIELDS = 1;

   /// <summary>The flag of a program that asks for a choice.</summary>
   public const int ASKS = 2;

   /// <summary>The flag of a program that draws random numbers.</summary>
   public const int DRAWS = 4;

   /// <summary>Its number.</summary>
   public required int index { get; init; }

   /// <summary>Its owner's number.</summary>
   public required int owner { get; init; }

   /// <summary>What messages call it.</summary>
   public required string label { get; init; }

   /// <summary>Its syntax tree.</summary>
   public required JsonObject node { get; init; }

   /// <summary>Its hook; "" for a sub.</summary>
   public required string hook { get; init; }

   /// <summary>Whether it is a sub.</summary>
   public bool is_sub => hook.Length == 0;

   /// <summary>Its finished code.</summary>
   public byte[] code { get; set; } = [];

   /// <summary>What writes its code.</summary>
   public EffectAssembler assembler { get; } = new();

   /// <summary>The locals it needs itself.</summary>
   public int own_locals { get; set; }

   /// <summary>The first local it can use.</summary>
   public int first_local { get; set; }

   /// <summary>The locals it needs with everything it calls.</summary>
   public int locals { get; set; }

   /// <summary>The places of the stack it needs.</summary>
   public int stack { get; set; }

   /// <summary>Its flags.</summary>
   public int flags { get; set; }

   /// <summary>The most events it makes between two pauses.</summary>
   public int events { get; set; }

   /// <summary>Whether it may pause.</summary>
   public bool may_yield { get; set; }
}

/// <summary>What handles a hook or a point.</summary>
/// <param name="hook">The hook's or point's number.</param>
/// <param name="flags">Whether it is a point's, and whether it runs for each foe.</param>
/// <param name="program">Its program's number, or its point function's.</param>
internal readonly record struct EffectHandler(int hook, int flags, int program)
{
   /// <summary>The flag of a point's handler.</summary>
   public const int POINT = 1;

   /// <summary>The flag of a handler that runs for each foe.</summary>
   public const int PER_FOE = 2;

   /// <summary>Whether it handles a point.</summary>
   public bool is_point => (flags & POINT) != 0;
}

/// <summary>An owner of logic.</summary>
internal sealed class EffectOwner
{
   /// <summary>The flag of an owner whose name is shown.</summary>
   public const int ANNOUNCE = 1;

   /// <summary>Its kind.</summary>
   public required string kind { get; init; }

   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>Its number in its list.</summary>
   public required int id { get; init; }

   /// <summary>Its tags, a bit each.</summary>
   public required int tags { get; init; }

   /// <summary>Its flags.</summary>
   public required int flags { get; init; }

   /// <summary>Its handlers.</summary>
   public List<EffectHandler> handlers { get; } = [];
}

/// <summary>A point's handler as a function.</summary>
/// <param name="label">What messages and comments call it.</param>
/// <param name="point">The point.</param>
/// <param name="node">Its syntax tree.</param>
/// <param name="function">The function.</param>
internal sealed record PointFunction(string label, string point, JsonObject node, PureHandler function);

/// <summary>A local.</summary>
/// <param name="slot">Its number.</param>
/// <param name="kind">What its value is.</param>
/// <param name="range">Its values, when known.</param>
internal sealed record EffectLocal(int slot, string kind, Bounds? range);

/// <summary>The locals that are known where the compiler is.</summary>
internal sealed class EffectScope
{
   private readonly List<Dictionary<string, EffectLocal>> blocks = [[]];
   private int next;

   /// <summary>The most locals at one time.</summary>
   public int most { get; private set; }

   /// <summary>A local by its name, or null.</summary>
   public EffectLocal? find(string name)
   {
      return Enumerable.Reverse(blocks).Select(block => block.GetValueOrDefault(name)).FirstOrDefault(one =>
                                                                                                      one is not null);
   }

   /// <summary>Takes some locals.</summary>
   public int allocate(int count = 1)
   {
      int slot = next;
      next += count;
      most = Math.Max(most, next);
      return slot;
   }

   /// <summary>Names a local.</summary>
   public void declare(string name, EffectLocal local) => blocks[^1][name] = local;

   /// <summary>Forgets what a local's values are.</summary>
   public void forget_range(string name)
   {
      Dictionary<string, EffectLocal> block = Enumerable.Reverse(blocks).First(one => one.ContainsKey(name));
      block[name] = block[name] with { range = null };
   }

   /// <summary>Opens a block; the result closes it.</summary>
   public int open()
   {
      blocks.Add([]);
      return next;
   }

   /// <summary>Closes a block.</summary>
   public void close(int mark)
   {
      blocks.RemoveAt(blocks.Count - 1);
      next = mark;
   }
}

/// <summary>Where the compiler is.</summary>
internal sealed record EffectContext
{
   /// <summary>The program's label, or "".</summary>
   public string label { get; init; } = "";

   /// <summary>The owner's kind.</summary>
   public string owner_kind { get; init; } = "";

   /// <summary>The owner's name.</summary>
   public string owner_name { get; init; } = "";

   /// <summary>The hook or the point.</summary>
   public string hook { get; init; } = "";

   /// <summary>What the hook is, or null.</summary>
   public HookSpec? spec { get; init; }

   /// <summary>Whether the program may pause.</summary>
   public bool may_yield { get; init; }

   /// <summary>Whether it is a sub.</summary>
   public bool in_sub { get; init; }

   /// <summary>Whether it is a point's handler.</summary>
   public bool in_point { get; init; }

   /// <summary>Its source file, or "".</summary>
   public string file { get; init; } = "";
}

/// <summary>The most events of some code: before its first pause, between pauses and after the last.</summary>
/// <param name="through">When it never pauses, or null when it always does.</param>
/// <param name="first">Before the first pause.</param>
/// <param name="inner">Between two pauses.</param>
/// <param name="last">After the last pause.</param>
internal sealed record EventCount(int? through = 0, int? first = null, int? inner = null, int? last = null)
{
   /// <summary>A pause.</summary>
   public static readonly EventCount PAUSE = new(null, 0, null, 0);

   /// <summary>The most events between two pauses.</summary>
   public int worst => new[] { through, first, inner, last, 0 }.Max()!.Value;

   /// <summary>This code and then other code.</summary>
   public EventCount then(EventCount other)
   {
      return new EventCount(through + other.through, most(first, through + other.first),
                            most(inner, other.inner, last + other.first), most(other.last, last + other.through));
   }

   /// <summary>This code or other code.</summary>
   public EventCount or(EventCount other)
   {
      return new EventCount(most(through, other.through), most(first, other.first), most(inner, other.inner),
                            most(last, other.last));
   }

   /// <summary>This code up to so many times.</summary>
   public EventCount times(int count)
   {
      return new EventCount().or(Enumerable.Repeat(this, count).Aggregate(new EventCount(),
                                                                          (all, one) => all.then(one)));
   }

   private static int? most(params IEnumerable<int?> counts) => counts.Max();
}
