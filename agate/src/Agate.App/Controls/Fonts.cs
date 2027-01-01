using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>The letters a text is written with.</summary>
internal enum FontKind
{
   /// <summary>The system's font for messages and controls.</summary>
   Plain,

   /// <summary>The same, bold: headings.</summary>
   Bold,

   /// <summary>Letters of one width.</summary>
   Mono,
}

/// <summary>The fonts the application uses, and the room texts take in them.</summary>
internal static unsafe class Fonts
{
   private const string MONO_NAME = "Courier New";

   /// <summary>Sizes of texts measured before; every layout asks for them again.</summary>
   private static readonly Dictionary<(string text, FontKind kind, int width), (int w, int h)> measured = [];
   private const int MOST_REMEMBERED = 5000;

   private static readonly nint[] fonts = new nint[Enum.GetValues<FontKind>().Length];

   /// <summary>The system's handle of a font.</summary>
   public static nint get(FontKind kind)
   {
      ref nint font = ref fonts[(int)kind];

      if (font == 0)
      {
         font = make(kind);
      }

      return font;
   }

   /// <summary>The room a text takes.</summary>
   /// <param name="text">The text.</param>
   /// <param name="kind">Its font.</param>
   /// <param name="width">The width at which it goes on in the next line, or 0 for never.</param>
   public static (int w, int h) measure(string text, FontKind kind = FontKind.Plain, int width = 0)
   {
      if (measured.TryGetValue((text, kind, width), out (int w, int h) known))
      {
         return known;
      }

      nint context = Win32.GetDC(0);
      nint old_font = Win32.SelectObject(context, get(kind));
      Rect rect = new() { right = width };

      // An empty text still takes a line.
      Win32.DrawTextW(context, text.Length > 0 ? text : " ", -1, ref rect,
                      SystemCode.TEXT_MEASURE | SystemCode.TEXT_NO_PREFIX |
                      (width > 0 ? SystemCode.TEXT_WRAP | SystemCode.TEXT_BREAKS_WORDS : 0));
      Win32.SelectObject(context, old_font);
      Win32.ReleaseDC(0, context);

      if (measured.Count >= MOST_REMEMBERED)
      {
         measured.Clear();
      }

      return measured[(text, kind, width)] = (rect.right, rect.bottom);
   }

   private static nint make(FontKind kind)
   {
      // NONCLIENTMETRICSW as Windows XP knows it: five numbers, then fonts with numbers between them. The font of
      // message boxes is the last one.
      const int METRICS_SIZE = 500;
      const int FONT_SIZE = 92;
      byte* metrics = stackalloc byte[METRICS_SIZE];
      *(int*)metrics = METRICS_SIZE;
      Win32.SystemParametersInfoW(SystemCode.GET_FONTS, METRICS_SIZE, metrics, 0);
      byte* font = metrics + METRICS_SIZE - FONT_SIZE;

      // Fields of LOGFONTW, by their place in it.
      const int WEIGHT = 16;
      const int PITCH = 27;
      const int NAME = 28;
      const int BOLD_WEIGHT = 700;
      const byte ONE_WIDTH = 0x31;

      if (kind == FontKind.Bold)
      {
         *(int*)(font + WEIGHT) = BOLD_WEIGHT;
      }
      else if (kind == FontKind.Mono)
      {
         font[PITCH] = ONE_WIDTH;
         Span<char> name = new(font + NAME, (FONT_SIZE - NAME) / sizeof(char));
         name.Clear();
         MONO_NAME.CopyTo(name);
      }

      return Win32.CreateFontIndirectW(font);
   }
}
