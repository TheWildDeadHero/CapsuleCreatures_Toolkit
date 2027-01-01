using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

/// <summary>The numbers of effect logic: 32 bits that stop at their ends.</summary>
internal static class EffectNumbers
{
   /// <summary>The number a node of the syntax tree is, or null.</summary>
   public static BigInteger? of(object? node)
   {
      return node switch { long value => value, BigInteger value => value, _ => null };
   }

   /// <summary>A number as the syntax tree holds it.</summary>
   public static object value(BigInteger number)
   {
      return number >= long.MinValue && number <= long.MaxValue ? (object)(long)number : number;
   }

   /// <summary>A number moved into 32 bits.</summary>
   public static long saturated(BigInteger number)
   {
      return (long)BigInteger.Max(int.MinValue, BigInteger.Min(int.MaxValue, number));
   }

   /// <summary>A decimal number in 256ths, rounded.</summary>
   public static BigInteger decimal_q8(string text)
   {
      string[] parts = text.Split('.');
      BigInteger scale = BigInteger.Pow(10, parts[1].Length);
      BigInteger number = BigInteger.Parse(parts[0] + parts[1]);
      return (number * EffectLimits.Q8_ONE * 2 + scale) / (scale * 2);
   }

   /// <summary>A decimal number without needless zeros.</summary>
   public static string normal_decimal(string text)
   {
      string[] parts = text.Split('.');
      string fraction = parts[1].TrimEnd('0');
      return $"{BigInteger.Parse(parts[0])}.{(fraction.Length > 0 ? fraction : "0")}";
   }

   /// <summary>A shift's count.</summary>
   public static int shift_count(BigInteger count)
   {
      return (int)BigInteger.Max(0, BigInteger.Min(EffectLimits.MAX_SHIFT, count));
   }

   /// <summary>An operator's result as the machine computes it.</summary>
   public static long apply(string op, long a, long b)
   {
      return op switch
      {
         "+" => saturated(a + b), "-" => saturated(a - b), "*" => saturated(a * b),
         "/" => b == 0 ? 0 : saturated(a / b), "%" => b == 0 ? 0 : a % b,
         "<<" => saturated((BigInteger)a << shift_count(b)), ">>" => a >> shift_count(b), "==" => a == b ? 1 : 0,
         "!=" => a != b ? 1 : 0, "<" => a < b ? 1 : 0, "<=" => a <= b ? 1 : 0, ">" => a > b ? 1 : 0,
         ">=" => a >= b ? 1 : 0, _ => throw new ManifestError($"unknown operator {JsonText.repr(op)}"),
      };
   }

   /// <summary>A number times 256ths.</summary>
   public static long multiply_q8(long number, long factor)
   {
      return saturated(((BigInteger)number * factor) >> EffectLimits.Q8_SHIFT);
   }
}
