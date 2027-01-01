using System.Globalization;
using System.Numerics;
using System.Text.RegularExpressions;

namespace Jade.Core.Compilers;

/// <summary>An exact fraction in lowest terms, not negative or below zero as its numerator says.</summary>
/// <param name="numerator">The number above.</param>
/// <param name="denominator">The number below, above 0.</param>
public readonly partial record struct Fraction(BigInteger numerator, BigInteger denominator) : IComparable<Fraction>
{
   private const int MANTISSA_BITS = 52;
   private const int EXPONENT_MASK = 0x7FF;
   private const int EXPONENT_OFFSET = 1075;
   private const int PERCENT = 100;

   /// <summary>A fraction in lowest terms.</summary>
   public static Fraction of(BigInteger numerator, BigInteger denominator)
   {
      BigInteger shared = BigInteger.GreatestCommonDivisor(numerator, denominator);
      return new Fraction(numerator / shared, denominator / shared);
   }

   /// <summary>The exact value of a decimal number.</summary>
   public static Fraction of(double value)
   {
      long bits = BitConverter.DoubleToInt64Bits(Math.Abs(value));
      int exponent = (int)(bits >> MANTISSA_BITS) & EXPONENT_MASK;
      long mantissa = bits & (1L << MANTISSA_BITS) - 1 | (exponent > 0 ? 1L << MANTISSA_BITS : 0);
      int shift = Math.Max(exponent, 1) - EXPONENT_OFFSET;
      BigInteger whole = value < 0 ? -mantissa : mantissa;
      return shift >= 0 ? of(whole << shift, 1) : of(whole, BigInteger.One << -shift);
   }

   /// <summary>A text such as "1/10" or "12.5%", or null when it is no such number.</summary>
   public static Fraction? parse(string text)
   {
      if (ratio().Match(text) is { Success: true } parts &&
          number(parts.Groups["below"].Value) is { IsZero: false } below)
      {
         return of(number(parts.Groups["above"].Value), below);
      }

      if (percentage().Match(text) is not { Success: true } match)
      {
         return null;
      }

      string digits = match.Groups["value"].Value;
      int point = digits.IndexOf('.');
      int decimals = point < 0 ? 0 : digits.Length - point - 1;
      return of(number(digits.Replace(".", "")), BigInteger.Pow(10, decimals) * PERCENT);
   }

   /// <summary>The sum of two fractions.</summary>
   public static Fraction operator +(Fraction a, Fraction b)
   {
      return of(a.numerator * b.denominator + b.numerator * a.denominator, a.denominator * b.denominator);
   }

   /// <summary>A fraction times a whole number.</summary>
   public static Fraction operator *(Fraction a, BigInteger times) => of(a.numerator * times, a.denominator);

   /// <summary>Below, equal or above another: negative, 0 or positive.</summary>
   public int CompareTo(Fraction other)
   {
      return (numerator * other.denominator).CompareTo(other.numerator * denominator);
   }

   /// <summary>The fraction as "1/8", or "2" for a whole number.</summary>
   public override string ToString() => denominator.IsOne ? $"{numerator}" : $"{numerator}/{denominator}";

   /// <summary>The fraction as "5%" or "12.5%", or as "1/3" when two decimals do not give it exactly.</summary>
   public string to_percent()
   {
      Fraction hundredths = this * PERCENT * PERCENT;
      return hundredths.denominator.IsOne
         ? ((decimal)hundredths.numerator / PERCENT).ToString("0.##", CultureInfo.InvariantCulture) + "%"
         : ToString();
   }

   /// <summary>Its nearest decimal number.</summary>
   public double to_double() => (double)numerator / (double)denominator;

   /// <summary>The nearest fraction whose denominator is not above a limit.</summary>
   public Fraction limited(int highest)
   {
      if (denominator <= highest)
      {
         return this;
      }

      (BigInteger p0, BigInteger q0, BigInteger p1, BigInteger q1) = (0, 1, 1, 0);
      (BigInteger n, BigInteger d) = (numerator, denominator);

      while (true)
      {
         BigInteger a = floor(n, d);
         BigInteger q2 = q0 + a * q1;

         if (q2 > highest)
         {
            break;
         }

         (p0, q0, p1, q1) = (p1, q1, p0 + a * p1, q2);
         (n, d) = (d, n - a * d);
      }

      BigInteger k = (highest - q0) / q1;

      // The two best candidates; the one with the smaller denominator wins a tie.
      return 2 * d * (q0 + k * q1) <= denominator ? of(p1, q1) : of(p0 + k * p1, q0 + k * q1);
   }

   /// <summary>The largest whole number not above a quotient.</summary>
   public static BigInteger floor(BigInteger n, BigInteger d)
   {
      BigInteger quotient = BigInteger.DivRem(n, d, out BigInteger rest);
      return rest.Sign < 0 ? quotient - 1 : quotient;
   }

   private static BigInteger number(string digits) => BigInteger.Parse(digits, CultureInfo.InvariantCulture);

   [GeneratedRegex(@"^\s*(?<above>[0-9]+)\s*/\s*(?<below>[0-9]+)\s*\z")]
   private static partial Regex ratio();

   [GeneratedRegex(@"^\s*(?<value>[0-9]+(?:\.[0-9]+)?)\s*%\s*\z")]
   private static partial Regex percentage();
}
