using System.Collections.Frozen;

namespace Jade.Core.Text;

/// <summary>A generic control of a text: its code, and how many bytes each argument takes.</summary>
/// <param name="code">The byte after the control escape.</param>
/// <param name="widths">The arguments' widths in bytes.</param>
public sealed record TextControl(int code, params int[] widths);

/// <summary>The codes of the engine's 8-bit texts that are no characters.</summary>
public static class TextCodes
{
   /// <summary>Highest code a character may have.</summary>
   public const int MAX_GLYPH = 0xF9;

   /// <summary>Most characters a font holds.</summary>
   public const int MAX_FONT_GLYPHS = MAX_GLYPH + 1;

   /// <summary>Wait for a button, then go on.</summary>
   public const int PROMPT = 0xFA;

   /// <summary>Wait for a button, then clear the box.</summary>
   public const int PAGE_BREAK = 0xFB;

   /// <summary>The next byte names a control.</summary>
   public const int CONTROL = 0xFC;

   /// <summary>The next byte names a placeholder.</summary>
   public const int PLACEHOLDER = 0xFD;

   /// <summary>Go on in the next line.</summary>
   public const int NEWLINE = 0xFE;

   /// <summary>The text ends.</summary>
   public const int END = 0xFF;

   /// <summary>The space's code on every page.</summary>
   public const int SPACE = 0x20;

   /// <summary>The code of the digit 0 on every page; the other digits follow it.</summary>
   public const int DIGIT_ZERO = 0x30;

   /// <summary>First argument byte of a game's own placeholders.</summary>
   public const int FIRST_FIELD = 0x80;

   /// <summary>Last argument byte of a game's own placeholders.</summary>
   public const int LAST_FIELD = 0xFE;

   /// <summary>Most placeholders a game declares.</summary>
   public const int MAX_FIELD_PLACEHOLDERS = LAST_FIELD - FIRST_FIELD + 1;

   /// <summary>Most codes one of a game's placeholders expands to.</summary>
   public const int MAX_PLACEHOLDER_CODES = 24;

   /// <summary>Codes of a control escape before its arguments.</summary>
   public const int CONTROL_HEAD = 2;

   /// <summary>Codes of a placeholder escape.</summary>
   public const int PLACEHOLDER_CODES = 2;

   /// <summary>Most characters a font may have when text is on BG3, where screen blocks follow its tiles.</summary>
   public const int BG3_MAX_FONT_GLYPHS = 96;

   /// <summary>The battle's placeholders and their argument bytes.</summary>
   public static readonly IReadOnlyDictionary<string, int> BATTLE_PLACEHOLDERS = new OrderedDictionary<string, int>
   {
      ["user"] = 0, ["target"] = 1, ["move"] = 2, ["value"] = 3, ["stat"] = 4, ["party"] = 5, ["passive"] = 6,
      ["item"] = 7, ["status"] = 8,
   };

   /// <summary>The controls without arguments that have a code of their own.</summary>
   public static readonly FrozenDictionary<string, int> SIMPLE_CONTROLS =
      new Dictionary<string, int> { ["prompt"] = PROMPT, ["page"] = PAGE_BREAK }.ToFrozenDictionary();

   /// <summary>The generic controls.</summary>
   public static readonly IReadOnlyDictionary<string, TextControl> CONTROLS = new OrderedDictionary<string, TextControl>
   {
      ["color"] = new(0x01, 1), ["highlight"] = new(0x02, 1), ["shadow"] = new(0x03, 1),
      ["colors"] = new(0x04, 1, 1, 1), ["palette"] = new(0x05, 1), ["font"] = new(0x06, 1),
      ["reset_font"] = new(0x07), ["pause"] = new(0x08, 1), ["wait_button"] = new(0x09), ["wait_se"] = new(0x0A),
      ["bgm"] = new(0x0B, 2), ["escape"] = new(0x0C, 1), ["shift_right"] = new(0x0D, 1),
      ["shift_down"] = new(0x0E, 1), ["fill"] = new(0x0F), ["se"] = new(0x10, 2), ["clear"] = new(0x11, 1),
      ["skip_to"] = new(0x12, 1), ["clear_to"] = new(0x13, 1), ["min_spacing"] = new(0x14, 1),
      ["lang_jp"] = new(0x15), ["lang_en"] = new(0x16), ["pause_music"] = new(0x17), ["resume_music"] = new(0x18),
      ["scroll"] = new(0x19), ["icon"] = new(0x1A, 1), ["name_end"] = new(0x1B), ["dynamic"] = new(0x1C, 1),
   };

   private static readonly FrozenDictionary<int, TextControl> by_code =
      CONTROLS.Values.ToFrozenDictionary(control => control.code);

   /// <summary>The control with a code, or null.</summary>
   public static TextControl? control(int code) => by_code.GetValueOrDefault(code);

   /// <summary>How many codes the control escape at a position takes.</summary>
   public static int control_length(IReadOnlyList<int> codes, int position)
   {
      return position + 1 >= codes.Count ? 1 : CONTROL_HEAD + (control(codes[position + 1])?.widths.Sum() ?? 0);
   }
}
