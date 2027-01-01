using Jade.Core.Assets.Animation;
using Jade.Core.Assets.Boxes;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Json;

namespace Jade.Core.Assets.Menus;

/// <summary>A list's scroll arrows in a frame.</summary>
/// <param name="up">Whether the upper one shows.</param>
/// <param name="down">Whether the lower one shows.</param>
/// <param name="up_shift">Pixels the upper one is moved down.</param>
/// <param name="down_shift">Pixels the lower one is moved down.</param>
public readonly record struct MenuArrows(bool up, bool down, int up_shift, int down_shift);

/// <summary>A menu run with a script's keys, frame by frame.</summary>
public sealed class MenuRun
{
   /// <summary>Most frames of a run.</summary>
   public const int MOST_FRAMES = 3600;

   private const int FRAMES_AFTER_ANSWER = 1;
   private const int TURN = 256;
   private const int ANGLE_PER_STEP = 256;
   private const int SINE_DIVISOR = 64;
   private const int ARROW_WIDTH = 7;
   private const int ARROW_ROWS = 4;
   private const int ARROW_GAP = 1;

   private MenuRun(JsonObject style, int width, int height) =>
      (this.style, this.width, this.height) = (style, width, height);

   /// <summary>The style with the window the menu opened in.</summary>
   public JsonObject style { get; }

   /// <summary>Pixels across the window.</summary>
   public int width { get; }

   /// <summary>Pixels down it.</summary>
   public int height { get; }

   /// <summary>The window's palette entries after each frame.</summary>
   public List<byte[]> frames { get; } = [];

   /// <summary>The option under the cursor after each frame.</summary>
   public List<int> cursors { get; } = [];

   /// <summary>The first option on show after each frame.</summary>
   public List<int> scrolls { get; } = [];

   /// <summary>The arrows after each frame; empty for a menu without.</summary>
   public List<MenuArrows> arrows { get; } = [];

   /// <summary>What happened, with its frame.</summary>
   public List<(int frame, string text)> events { get; } = [];

   /// <summary>The answer and its frame, or null.</summary>
   public (int option, int frame)? answer { get; private set; }

   /// <summary>Runs a style's menu.</summary>
   /// <param name="style">The style.</param>
   /// <param name="font">Its font.</param>
   /// <param name="items">The options' texts, as codes.</param>
   /// <param name="folder">The manifest's folder.</param>
   /// <param name="placeholders">What placeholders stand for.</param>
   public static MenuRun of(JsonObject style, CompiledFont font, IReadOnlyList<IReadOnlyList<int>> items, string folder,
                            IReadOnlyDictionary<int, IReadOnlyList<int>>? placeholders = null)
   {
      MenuPreview preview = MenuPreview.of(style);
      MenuOptions options = options_of(style, items, font);
      JsonObject fitted = fitted_style(style, options, font);
      Dictionary<string, int> numbers = MenuStyles.numbers(style);
      TextWindow window = new(BoxStyle.settings(fitted, folder), font, null, placeholders);
      MenuRun run = new(fitted, window.width, window.height);
      int frame = 0;
      Menu menu = new(window, numbers, options, (what, sound) => run.events.Add((frame, $"sound {sound} ({what})")));
      Bounce? bounce = menu.is_list && numbers[MenuStyles.ARROW_SPRITE] != 0 ? new Bounce(numbers) : null;
      PadReader pad = new(preview.repeat.start, preview.repeat.every);
      List<int> keys = MenuKeys.parse(preview.script);
      int after = 0;
      run.keep(window, menu, bounce);

      while (frame < keys.Count && after <= FRAMES_AFTER_ANSWER)
      {
         PadFrame now = pad.read(keys[frame]);
         frame++;

         if (run.answer is not null)
         {
            after++;
         }
         else if (menu.update(now) is int answer and not Menu.NOTHING)
         {
            run.answer = (answer, frame);
            run.events.Add((frame, answer == Menu.CANCEL ? "cancel" : $"chose option {answer}"));
         }

         bounce?.update(menu.scroll, menu.count - menu.shown);
         run.keep(window, menu, bounce);
      }

      return run;
   }

   /// <summary>The number of the nearest frame there is.</summary>
   public int nearest(int number) => Math.Clamp(number, 0, frames.Count - 1);

   /// <summary>The screen after a frame.</summary>
   public PixelImage draw(int frame, string folder)
   {
      frame = nearest(frame);
      PixelImage image = BoxPicture.draw(style, folder, width, height, frames[frame]);

      if (arrows.Count > 0)
      {
         TextPens pens = BoxStyle.pens(style);
         MenuArrows shown = arrows[frame];
         int middle = BoxStyle.window(style, "x") * BoxLimits.TILE + width / (1 + 1);
         int top = BoxStyle.window(style, "y") * BoxLimits.TILE;

         if (shown.up)
         {
            triangle(image, middle, top - ARROW_GAP - ARROW_ROWS + shown.up_shift, true,
                     BoxPicture.rgb(pens, pens.ink));
         }

         if (shown.down)
         {
            triangle(image, middle, top + height + ARROW_GAP + shown.down_shift, false, BoxPicture.rgb(pens, pens.ink));
         }
      }

      return image;
   }

   /// <summary>How long it ran and what happened.</summary>
   public override string ToString()
   {
      string said = events.Count > 0 ? string.Join("; ", events.Select(e => $"{e.frame}: {e.text}"))
         : "nothing happened";
      return $"{frames.Count - 1} frames; {said}";
   }

   private void keep(TextWindow window, Menu menu, Bounce? bounce)
   {
      frames.Add(frames.Count > 0 && window.pixels.AsSpan().SequenceEqual(frames[^1]) ? frames[^1]
                 : [.. window.pixels]);
      cursors.Add(menu.cursor);
      scrolls.Add(menu.scroll);

      if (bounce is not null)
      {
         arrows.Add(bounce.state);
      }
   }

   private static MenuOptions options_of(JsonObject style, IReadOnlyList<IReadOnlyList<int>> items, CompiledFont font)
   {
      MenuPreview preview = MenuPreview.of(style);
      MenuOptions options = new() { items = items, cursor = preview.cursor, cancel = preview.cancel };

      if (preview.kind == MenuPreview.LIST)
      {
         return options with { shown = preview.shown };
      }

      int widest = items.Select(item => TypingRun.line_width(font, item)).DefaultIfEmpty().Max();
      int fitted = tiles_for(MenuStyles.numbers(style)["option_x"] + widest) * BoxLimits.TILE;
      return preview.kind != MenuPreview.GRID ? options
         : options with
         {
            columns = Math.Max(preview.columns, 1),
            option_width = preview.option_width != 0 ? preview.option_width : fitted,
         };
   }

   /// <summary>The style with the window at the preview's place and, if asked, as large as its options.</summary>
   private static JsonObject fitted_style(JsonObject style, MenuOptions options, CompiledFont font)
   {
      JsonObject fitted = JsonValues.copy_object(style);
      JsonObject window = fitted.child_or_new(BoxSettings.WINDOW);
      MenuPreview preview = MenuPreview.of(style);

      foreach ((string name, long? place) in (ReadOnlySpan<(string, long?)>)[("x", preview.x), ("y", preview.y)])
      {
         if (place is long cell)
         {
            window[name] = cell;
         }
      }

      int count = options.items.Count;

      if (!preview.fit || count == 0)
      {
         return fitted;
      }

      Dictionary<string, int> n = MenuStyles.numbers(style);
      int rows = options.columns == 1 && options.shown > 0 && options.shown < count ? options.shown
         : (count + options.columns - 1) / options.columns;
      int across = n["option_x"] + (options.columns > 1 ? options.option_width * options.columns
                                       : options.items.Max(item => TypingRun.line_width(font, item)));
      int down = n["top"] + rows * Math.Max(n["row_height"], font.line_height);
      window["width"] = (long)Math.Max(1, tiles_for(across));
      window["height"] = (long)Math.Max(1, tiles_for(down));
      return fitted;
   }

   private static int tiles_for(int pixels) => (pixels + BoxLimits.TILE - 1) / BoxLimits.TILE;

   private static void triangle(PixelImage image, int middle, int top, bool is_up, (byte, byte, byte) color)
   {
      for (int row = 0; row < ARROW_ROWS; row++)
      {
         int half = Math.Min(is_up ? row : ARROW_ROWS - 1 - row, ARROW_WIDTH / (1 + 1));

         for (int x = middle - half; x <= middle + half; x++)
         {
            BoxPicture.put(image, x, top + row, color);
         }
      }
   }

   /// <summary>Moves a list's arrows up and down.</summary>
   private sealed class Bounce(IReadOnlyDictionary<string, int> style)
   {
      private int up_phase;
      private int down_phase;
      private bool is_started;

      public MenuArrows state { get; private set; }

      public void update(int scroll, int last_scroll)
      {
         if (!is_started)
         {
            // The first frame starts them; they show from the next one on.
            is_started = true;
            return;
         }

         state = new MenuArrows(scroll != 0, scroll != last_scroll, shift(up_phase), shift(down_phase));
         up_phase = (up_phase + style["arrow_speed"]) % TURN;

         // The lower one runs backwards.
         down_phase = (down_phase - style["arrow_speed"] + TURN) % TURN;
      }

      private int shift(int phase)
      {
         return AffineMath.sine(phase * ANGLE_PER_STEP) / SINE_DIVISOR * style["arrow_amplitude"] / TURN;
      }
   }
}
