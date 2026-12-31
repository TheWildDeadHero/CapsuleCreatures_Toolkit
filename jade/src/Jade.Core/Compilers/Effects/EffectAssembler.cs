using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>Writes the code of a program.</summary>
internal sealed class EffectAssembler
{
   private const int BYTE_BITS = 8;
   private readonly List<byte> code = [];
   private readonly List<int> labels = [];
   private readonly List<(int at, int label)> patches = [];

   /// <summary>Where the code names locals, which move when subs are called.</summary>
   public List<int> local_places { get; } = [];

   /// <summary>Where the next instruction comes.</summary>
   public int here => code.Count;

   /// <summary>A new label.</summary>
   public int label()
   {
      labels.Add(-1);
      return labels.Count - 1;
   }

   /// <summary>Puts a label at the next instruction.</summary>
   public void place(int label) => labels[label] = here;

   /// <summary>Adds an instruction.</summary>
   public void emit(string op, params IReadOnlyList<int> values) => write(op, values, null);

   /// <summary>Adds an instruction that jumps to a label.</summary>
   public void jump(string op, int label, params IReadOnlyList<int> values) => write(op, values, label);

   /// <summary>Adds a number to the stack.</summary>
   public void push(System.Numerics.BigInteger number)
   {
      int value = (int)EffectNumbers.saturated(number);
      emit(value is >= sbyte.MinValue and <= sbyte.MaxValue ? "Push8"
              : value is >= short.MinValue and <= short.MaxValue ? "Push16" : "Push32", value);
   }

   /// <summary>The finished code.</summary>
   public byte[] finish()
   {
      foreach ((int at, int label) in patches)
      {
         code[at] = (byte)labels[label];
         code[at + 1] = (byte)(labels[label] >> BYTE_BITS);
      }

      return code.ToArray();
   }

   /// <summary>The most places of the stack some code needs.</summary>
   /// <param name="code">The code.</param>
   /// <param name="callees">What the subs it calls need, by their numbers.</param>
   public static int stack_of(byte[] code, IReadOnlyDictionary<int, int> callees)
   {
      List<(int at, EffectOp op, List<int> values)> all = EffectOps.instructions(code);
      Dictionary<int, int> index = all.Index().ToDictionary(one => one.Item.at, one => one.Index);
      Dictionary<int, int> depths = new() { [0] = 0 };
      Stack<int> open = new([0]);
      int most = 0;

      while (open.TryPop(out int at))
      {
         (int _, EffectOp op, List<int> values) = all[index[at]];
         int before = depths[at];
         int taken = op.pops + op.name switch { "Pick" => values[0], "SetTypes" => values[1], _ => 0 };
         int after = before - taken + op.pushes;

         if (before < taken)
         {
            throw new EffectError($"internal: stack underflow at {at} ({op.name})");
         }

         most = Math.Max(most, Math.Max(after, op.name == "Call" ? before + callees.GetValueOrDefault(values[0]) : 0));

         foreach (int next in successors(all, index[at]))
         {
            if (depths.TryAdd(next, after))
            {
               open.Push(next);
            }
            else if (depths[next] != after)
            {
               throw new EffectError($"internal: stack depth {depths[next]} and {after} meet at {next}");
            }
         }
      }

      return most;
   }

   private static IEnumerable<int> successors(List<(int at, EffectOp op, List<int> values)> all, int i)
   {
      (int _, EffectOp op, List<int> values) = all[i];

      if (!EffectOps.TERMINAL.Contains(op.name) && op.name != "Jmp" && i + 1 < all.Count)
      {
         yield return all[i + 1].at;
      }

      int offset = op.operands.ToList().IndexOf(OperandKind.Offset);

      if (offset >= 0)
      {
         yield return values[offset];
      }
   }

   private void write(string name, IReadOnlyList<int> values, int? label)
   {
      int number = EffectOps.number(name);
      Queue<int> left = new(values);
      code.Add((byte)number);

      foreach (OperandKind kind in EffectOps.OPS[number].operands)
      {
         if (kind == OperandKind.Offset && label is int target)
         {
            patches.Add((here, target));
            code.AddRange([0, 0]);
            continue;
         }

         int value = left.Dequeue();
         int subject = value & EffectSubjects.BASE_MASK;

         if (kind == OperandKind.Local || (kind == OperandKind.Subject && subject >= EffectSubjects.LOCAL &&
                                           subject < EffectSubjects.LOCAL + LOCALS))
         {
            local_places.Add(here);
         }

         for (int i = 0; i < EffectOps.size_of(kind); i++)
         {
            code.Add((byte)(value >> (BYTE_BITS * i)));
         }
      }
   }
}

/// <summary>The numbers of what an instruction is about.</summary>
internal static class EffectSubjects
{
   /// <summary>The owner's creature.</summary>
   public const int HOLDER = 0;

   /// <summary>The other creature.</summary>
   public const int OTHER = 1;

   /// <summary>The move's user.</summary>
   public const int USER = 2;

   /// <summary>The move's target.</summary>
   public const int TARGET = 3;

   /// <summary>The move.</summary>
   public const int MOVE = 4;

   /// <summary>The field.</summary>
   public const int FIELD = 5;

   /// <summary>Nothing.</summary>
   public const int NONE = 6;

   /// <summary>The first local that holds a creature.</summary>
   public const int LOCAL = 0x10;

   /// <summary>The first creature of a combination.</summary>
   public const int INPUT = 0x21;

   /// <summary>Added for a creature's side.</summary>
   public const int SIDE = 0x80;

   /// <summary>The bits without the side's.</summary>
   public const int BASE_MASK = 0x7F;
}
