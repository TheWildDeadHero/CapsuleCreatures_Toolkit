namespace Jade.Core.Compilers.Battles;

/// <summary>Writes the course of a turn as C++.</summary>
internal static class TurnWriter
{
   private const int MOVE_PRIORITY = 1;

   /// <summary>The lines inside the battle's rules.</summary>
   public static List<string> write(TurnInfo turn)
   {
      int sources = TurnCompiler.SOURCES.Count;
      IEnumerable<string> phases = turn.end.Select(
         one => $"{{{one.phase}, {one.each}, {one.sources.Count}, {padded(one.sources, sources)}}}").Concat(
         Enumerable.Repeat($"{{0, 0, 0, {padded([], sources)}}}", TurnCompiler.MAX_END_PHASES - turn.end.Count));
      return
      [
         $"     {{{turn.run}, {turn.switching}, {turn.item}, {turn.move ?? 0}, " +
         $"{(turn.move is null ? MOVE_PRIORITY : 0)}, {turn.tie}, {turn.send_order}, {turn.start_hooks}, " +
         $"{padded(turn.effect_order, sources)}, {turn.end.Count}, {{",
         .. phases.Select(phase => $"        {phase},"), "     }},",
      ];
   }

   private static string padded(IReadOnlyList<int> values, int size)
   {
      return $"{{{string.Join(", ", values.Concat(Enumerable.Repeat(0, size - values.Count)))}}}";
   }
}
