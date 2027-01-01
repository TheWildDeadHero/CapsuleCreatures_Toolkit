using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Projects;

/// <summary>A field of the cartridge's wait state register.</summary>
/// <param name="name">Its name in the program.</param>
/// <param name="label">Its name for the user.</param>
/// <param name="shift">Its lowest bit.</param>
/// <param name="choices">Its values in the order of their bits: cycles as numbers, other things as texts.</param>
internal sealed record WaitField(string name, string label, int shift, params IReadOnlyList<object> choices);

/// <summary>The fields of the GBA's wait state register (WAITCNT).</summary>
internal static class WaitStates
{
   public static readonly IReadOnlyList<WaitField> fields =
   [
      new("sram", "SRAM wait states", 0, 4L, 3L, 2L, 8L),
      new("ws0_first", "ROM (WS0) first access", 2, 4L, 3L, 2L, 8L),
      new("ws0_second", "ROM (WS0) sequential access", 4, 2L, 1L),
      new("ws1_first", "WS1 first access", 5, 4L, 3L, 2L, 8L),
      new("ws1_second", "WS1 sequential access", 7, 4L, 1L),
      new("ws2_first", "WS2 first access", 8, 4L, 3L, 2L, 8L),
      new("ws2_second", "WS2 sequential access", 10, 8L, 1L),
      new("phi", "PHI terminal output", 11, "off", "4.19 MHz", "8.38 MHz", "16.78 MHz"),
      new("prefetch", "Prefetch buffer", 14, "off", "on"),
   ];

   /// <summary>Which of its choices a field has in a register value.</summary>
   public static int choice(WaitField field, int value) => (value >> field.shift) & (field.choices.Count - 1);

   /// <summary>A register value with another choice in one field.</summary>
   /// <exception cref="DocumentError">The field has no such choice.</exception>
   public static int with(int value, WaitField field, object? wanted)
   {
      int position = field.choices.ToList().IndexOf(wanted!);

      if (position < 0)
      {
         throw new DocumentError($"WAITCNT {field.name}: {JsonText.repr(wanted)} is not one of " +
                                 JsonText.repr(new JsonArray(field.choices)));
      }

      // Only the bits that belong to a field stay.
      int all_bits = fields.Sum(known => (known.choices.Count - 1) << known.shift);
      return (value & all_bits & ~((field.choices.Count - 1) << field.shift)) | (position << field.shift);
   }
}
