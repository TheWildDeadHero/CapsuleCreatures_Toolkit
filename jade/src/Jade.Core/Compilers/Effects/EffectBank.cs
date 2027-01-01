using Jade.Core.Compilers.Rulesets;

namespace Jade.Core.Compilers.Effects;

/// <summary>A program of a bank.</summary>
/// <param name="label">What tools call it.</param>
/// <param name="hook">Its hook; "" for a sub.</param>
/// <param name="offset">Where its code starts.</param>
/// <param name="length">The bytes of its code.</param>
/// <param name="stack">The places of the stack it needs.</param>
/// <param name="locals">The locals it needs.</param>
/// <param name="flags">Its flags (see <see cref="EffectProgram"/>).</param>
/// <param name="events">The most events between two pauses.</param>
internal sealed record BankProgram(string label, string hook, int offset, int length, int stack, int locals, int flags,
                                   int events);

/// <summary>An owner of a bank.</summary>
/// <param name="name">Its kind and name.</param>
/// <param name="kind">The number of its kind.</param>
/// <param name="id">Its number in its list.</param>
/// <param name="hooks">The hooks it handles, a bit each.</param>
/// <param name="points">The points it handles, a bit each.</param>
/// <param name="first">Its first handler.</param>
/// <param name="count">How many handlers it has.</param>
/// <param name="tags">Its tags.</param>
/// <param name="flags">Its flags.</param>
internal sealed record BankOwner(string name, int kind, int id, ulong hooks, uint points, int first, int count,
                                 int tags, int flags);

/// <summary>Compiled effect logic in one piece, as the engine holds it.</summary>
internal sealed class EffectBank
{
   private const int MAX_EVENTS = 0xFF;
   private const int WORD_BITS = 32;

   /// <summary>Joins what a compiler made.</summary>
   public EffectBank(EffectCompiler compiler)
   {
      List<byte> all = [];

      foreach (EffectProgram one in compiler.programs)
      {
         programs.Add(new BankProgram(one.label, one.hook, all.Count, one.code.Length, one.stack, one.locals, one.flags,
                                      Math.Min(one.events, MAX_EVENTS)));
         all.AddRange(one.code);
      }

      code = all.ToArray();
      points = compiler.points;
      point_names = compiler.point_names;
      compiler.owners.ForEach(add_owner);
   }

   /// <summary>The code of every program.</summary>
   public byte[] code { get; }

   /// <summary>The programs.</summary>
   public List<BankProgram> programs { get; } = [];

   /// <summary>The handlers, owner by owner.</summary>
   public List<EffectHandler> handlers { get; } = [];

   /// <summary>The owners.</summary>
   public List<BankOwner> owners { get; } = [];

   /// <summary>The points' functions.</summary>
   public IReadOnlyList<PointFunction> points { get; }

   /// <summary>The points of the battle.</summary>
   public IReadOnlyList<string> point_names { get; }

   /// <summary>The mask of an owner's hooks as C++.</summary>
   public static string write_mask(ulong hooks)
   {
      int words = (EffectHooks.HOOKS.Count + WORD_BITS - 1) / WORD_BITS;
      return "{{" + string.Join(", ", Enumerable.Range(0, words).Select(i =>
                                                                        $"0x{(uint)(hooks >> (i * WORD_BITS)):X8}u")) +
         "}}";
   }

   /// <summary>The code of a program.</summary>
   public byte[] code_of(BankProgram program) => code[program.offset..(program.offset + program.length)];

   /// <summary>The programs, their instructions and the owners as text.</summary>
   public string describe()
   {
      List<string> lines = [];

      foreach ((int i, BankProgram one) in programs.Index())
      {
         IEnumerable<string> marks = new[]
         {
            (EffectProgram.YIELDS, "yields"), (EffectProgram.ASKS, "asks"), (EffectProgram.DRAWS, "rng"),
         }.Where(mark => (one.flags & mark.Item1) != 0).Select(mark => ", " + mark.Item2);
         lines.Add($"program {i}: {one.label} (bytes {one.length}, stack {one.stack}, locals {one.locals}, events " +
                   $"{one.events}{string.Concat(marks)})");
         lines.AddRange(EffectOps.instructions(code_of(one)).Select(
            line => $"   {line.at:D4}  " +
                    $"{line.op.name}{(line.values.Count > 0 ? "  " : "")}{string.Join(' ', line.values)}"));
      }

      lines.AddRange(owners.Select(owner => $"owner {owner.name} (id {owner.id}, tags 0x{owner.tags:X4}, flags " +
                                      $"{owner.flags}): " + string.Join("; ",
                                                                        handlers.Skip(owner.first).Take(owner.count)
                                                                          .Select(describe))));
      return string.Join('\n', lines) + "\n";
   }

   private string describe(EffectHandler handler)
   {
      return handler.is_point
         ? $"point {point_names[handler.hook]} -> fn {handler.program}"
         : $"{EffectHooks.HOOKS[handler.hook].name}" +
           $"{((handler.flags & EffectHandler.PER_FOE) != 0 ? " per_foe" : "")} -> program {handler.program}";
   }

   private void add_owner(EffectOwner owner)
   {
      ulong hooks = owner.handlers.Where(one => !one.is_point).Aggregate(0UL, (all, one) => all | (1UL << one.hook));
      uint found = owner.handlers.Where(one => one.is_point).Aggregate(0U, (all, one) => all | (1U << one.hook));
      owners.Add(new BankOwner($"{owner.kind} {owner.name}", EffectHooks.OWNER_KINDS.IndexOf(owner.kind), owner.id,
                               hooks, found, handlers.Count, owner.handlers.Count, owner.tags, owner.flags));
      handlers.AddRange(owner.handlers);
   }
}
