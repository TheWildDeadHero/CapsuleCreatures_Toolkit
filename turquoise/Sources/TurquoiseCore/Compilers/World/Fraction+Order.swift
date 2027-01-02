extension Fraction: Comparable
{
   public static func < (a: Fraction, b: Fraction) -> Bool
   {
      // The denominators are above 0, so both sides may be multiplied by them.
      let (left, right) = (a.n.multipliedFullWidth(by: b.d), b.n.multipliedFullWidth(by: a.d))
      return (left.high, left.low) < (right.high, right.low)
   }
}
