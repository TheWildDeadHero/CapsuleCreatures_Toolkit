using System.Numerics;

namespace Jade.Core.Compilers.Rulesets;

/// <summary>The lowest and highest value something can have.</summary>
internal readonly record struct Bounds(long low, long high)
{
   /// <summary>The range of the 32-bit numbers every formula computes in.</summary>
   public static readonly Bounds INT32 = new(int.MinValue, int.MaxValue);

   /// <summary>False and true.</summary>
   public static readonly Bounds BOOL = new(0, 1);

   /// <summary>The smallest range that holds some values.</summary>
   public static Bounds around(IEnumerable<long> values)
   {
      List<long> all = values.ToList();
      return new Bounds(all.Min(), all.Max());
   }

   /// <summary>A value moved into the range.</summary>
   public long clamp(long value) => Math.Max(low, Math.Min(high, value));

   /// <summary>Both ends moved into the range.</summary>
   public Bounds clamp(Bounds other) => new(clamp(other.low), clamp(other.high));

   /// <summary>Whether another range lies inside this one.</summary>
   public bool holds(Bounds other) => other.low >= low && other.high <= high;

   /// <summary>The range as the messages write it.</summary>
   public override string ToString() => $"[{low}, {high}]";
}

/// <summary>A node of a formula's syntax tree.</summary>
internal abstract record FormulaNode
{
   /// <summary>The nodes below it.</summary>
   public virtual IEnumerable<FormulaNode> parts => [];

   /// <summary>The names of the inputs the tree reads.</summary>
   public HashSet<string> used_inputs()
   {
      HashSet<string> used = [];
      collect(this, used);
      return used;
   }

   private static void collect(FormulaNode node, HashSet<string> used)
   {
      if (node is VariableNode variable)
      {
         used.Add(variable.name);
      }

      foreach (FormulaNode part in node.parts)
      {
         collect(part, used);
      }
   }
}

/// <summary>A number.</summary>
internal sealed record NumberNode(BigInteger value) : FormulaNode;

/// <summary>An input or a variable.</summary>
internal sealed record VariableNode(string name) : FormulaNode;

/// <summary>A named constant.</summary>
internal sealed record ConstantNode(string name) : FormulaNode;

/// <summary>What an operator before its value does.</summary>
internal enum UnaryKind
{
   Negate,
   Not,
   Invert,
}

/// <summary>An operator before its value.</summary>
internal sealed record UnaryNode(UnaryKind kind, FormulaNode value) : FormulaNode
{
   public override IEnumerable<FormulaNode> parts => [value];
}

/// <summary>An operator between two values.</summary>
internal sealed record BinaryNode(string op, FormulaNode left, FormulaNode right) : FormulaNode
{
   public override IEnumerable<FormulaNode> parts => [left, right];
}

/// <summary>A call of a built-in function, a pipeline helper or a named formula.</summary>
internal sealed record CallNode(string name, IReadOnlyList<FormulaNode> arguments) : FormulaNode
{
   public override IEnumerable<FormulaNode> parts => arguments;
}
