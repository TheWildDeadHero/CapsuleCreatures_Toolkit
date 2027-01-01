using System.Collections.Frozen;
using Jade.Core.Compilers.Assets;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Sequences;

/// <summary>Turns one command of a sequence into the engine's.</summary>
/// <param name="owner">The sequence's compiler.</param>
/// <param name="page">The game's code page.</param>
internal sealed class CommandEncoder(SequenceCompiler owner, CodePage page)
{
   private const int BG_BITS = 2;
   private const int BIT = 1;
   private const int WEIGHT_BITS = 5;
   private const int U8_BITS = 8;
   private const int U16_BITS = 16;
   private const int MAX_WEIGHT = 16;
   private const int MAX_AMOUNT = 16;
   private const int LAST_VIDEO_MODE = 2;
   private const uint FADE_IN = 1;
   private const uint FADE_WHITE = 2;
   private const int ALIGN_SHIFT = 3;
   private const int TYPED_SHIFT = 5;
   private const string BG3 = "bg3";
   private const double SCALE_ONE = 256;
   private const double TURN_DEGREES = 360;
   private const double TURN_UNITS = 65536;

   private static readonly string[] wait_kinds =
      ["fade", "sprite", "text", "input", "song_end", "song_frame", "blend", "pal_fade", "window", "cond"];

   private static readonly string[] blend_modes = ["off", "alpha", "brighten", "darken"];
   private static readonly string[] text_targets = ["bg0", "bg1", "bg2", BG3, "box"];
   private static readonly string[] aligns = ["left", "center", "right"];

   /// <summary>The keys each command knows.</summary>
   private static readonly FrozenDictionary<string, FrozenSet<string>> known = new Dictionary<string, string>
   {
      ["end"] = "", ["wait"] = "frames", ["wait_for"] = "what slot keys frame cond", ["fade"] = "dir color frames",
      ["video_mode"] = "mode", ["bg_load"] = "bg asset", ["bg_show"] = "bg", ["bg_hide"] = "bg",
      ["bg_pos"] = "bg x y", ["bg_scroll"] = "bg vx vy", ["blend"] = "mode src tgt src_layers tgt_layers",
      ["blend_ramp"] = "src tgt frames", ["spr_load"] = "slot asset", ["spr_show"] = "slot", ["spr_hide"] = "slot",
      ["spr_pos"] = "slot x y", ["spr_move"] = "slot vx vy frames", ["spr_anim"] = "slot anim",
      ["spr_obj_window"] = "slot on", ["spr_affine"] = "slot scale angle frames", ["spr_blend"] = "slot on",
      ["emitter"] = "slot on asset", ["pal_anim"] = "slot on asset", ["pal_fade"] = "palettes color amount frames",
      ["scanline"] = "bg on asset", ["window"] = "win flags x0 y0 x1 y1", ["window_move"] = "win x0 y0 x1 y1 frames",
      ["text_box"] = "open x y w h", ["text_style"] = "style", ["text"] = "target x y align typed asset",
      ["text_clear"] = "target row rows", ["map_show"] = "asset", ["map_hide"] = "", ["map_camera"] = "x y",
      ["map_scroll"] = "vx vy", ["song"] = "asset fade_in", ["song_stop"] = "", ["song_fade"] = "frames",
      ["sfx"] = "asset", ["label"] = "name", ["jump"] = "to", ["if"] = "cond not to", ["repeat"] = "count",
      ["for_each"] = "list max", ["next"] = "", ["goto"] = "to",
   }.ToFrozenDictionary(e => e.Key, e => $"op {e.Value}".Split(' ', StringSplitOptions.RemoveEmptyEntries)
                                                        .ToFrozenSet());

   /// <summary>Refuses a command nobody knows, or keys it doesn't have.</summary>
   /// <returns>The command's name.</returns>
   public static string check(JsonObject command, string where)
   {
      if (command.get("op") is not string op || !known.TryGetValue(op, out FrozenSet<string>? keys))
      {
         throw new ManifestError($"{where}: unknown op {JsonText.repr(command.get("op"))}");
      }

      SequenceCompiler.check(command.Keys, keys, unknown => $"{where}: unknown keys {unknown} for {op}");
      return op;
   }

   /// <summary>Encodes a command; only a palette fade takes two.</summary>
   public IEnumerable<SequenceCommand> encode(string op, JsonObject command, string where)
   {
      return op == "pal_fade" ? palette_fade(command, where) : [encode_one(op, command, where)];
   }

   private SequenceCommand encode_one(string op, JsonObject c, string where)
   {
      uint number(string key, int bits, long? missing = null)
      {
         return SequenceValues.unsigned(c.get(key, missing), bits, where, key);
      }

      uint layer() => number("bg", BG_BITS);
      uint frames(long? missing = null) => number("frames", U16_BITS, missing);
      uint place(string key) => SequenceValues.position(c.get(key, 0L), where);
      uint speed(string key) => SequenceValues.speed(c.get(key, 0L), where);
      uint asset() => AssetInput.key_of(c.get("asset"), where);
      uint slot() => owner.sprite_slot(c.get("slot"), where);

      return op switch
      {
         "end" => new(SequenceOp.end),
         "wait" => new(SequenceOp.wait, 0, frames()),
         "wait_for" => wait_for(c, where),
         "fade" => fade(c, where),
         "video_mode" => new(SequenceOp.video_mode, video_mode(c, where)),
         "bg_load" => new(SequenceOp.bg_load, layer(), 0, asset()),
         "bg_show" => new(SequenceOp.bg_show, layer(), 1),
         "bg_hide" => new(SequenceOp.bg_show, layer()),
         "bg_pos" => new(SequenceOp.bg_pos, layer(), place("x"), place("y")),
         "bg_scroll" => new(SequenceOp.bg_scroll, layer(), speed("vx"), speed("vy")),
         "blend" => blend(c, where),
         "blend_ramp" => new(SequenceOp.blend_ramp, 0, weights(c, null, where), frames()),
         "spr_load" => new(SequenceOp.spr_load, slot(), 0, asset()),
         "spr_show" => new(SequenceOp.spr_show, slot(), 1),
         "spr_hide" => new(SequenceOp.spr_show, slot()),
         "spr_pos" => new(SequenceOp.spr_pos, slot(), place("x"), place("y")),
         "spr_move" => new(SequenceOp.spr_move, slot(), speed("vx"), speed("vy") | frames(0) << U16_BITS),
         "spr_anim" => new(SequenceOp.spr_anim, slot(), number("anim", U16_BITS)),
         "spr_obj_window" => new(SequenceOp.spr_obj_window, slot(), is_on(c, "on") ? 1u : 0),
         "spr_blend" => new(SequenceOp.spr_blend, slot(), is_on(c, "on") ? 1u : 0),
         "spr_affine" => affine(c, where),
         "emitter" => start_or_stop(SequenceOp.emitter, c, "slot", U8_BITS, where),
         "pal_anim" => start_or_stop(SequenceOp.pal_anim, c, "slot", U8_BITS, where),
         "scanline" => start_or_stop(SequenceOp.scanline, c, "bg", BG_BITS, where),
         "window" => new(SequenceOp.window, number("win", BIT), number("flags", U16_BITS, 0), rectangle(c, where)),
         "window_move" => new(SequenceOp.window_move, number("win", BIT), frames(), rectangle(c, where)),
         "text_box" => is_on(c, "open")
            ? new(SequenceOp.text_box, 1, 0, SequenceValues.packed(c, where, "x", "y", "w", "h"))
            : new(SequenceOp.text_box),
         "text_style" => new(SequenceOp.text_style, number("style", U8_BITS)),
         "text" => text(c, where),
         "text_clear" => new(SequenceOp.text_clear, text_target(c, where),
                             number("row", U8_BITS, 0) | number("rows", U8_BITS, 0) << U8_BITS),
         "map_show" => new(SequenceOp.map_show, 0, 0, asset()),
         "map_hide" => new(SequenceOp.map_show),
         "map_camera" => new(SequenceOp.map_camera, 0, place("x"), place("y")),
         "map_scroll" => new(SequenceOp.map_scroll, 0, speed("vx"), speed("vy")),
         "song" => new(SequenceOp.song, 0, number("fade_in", U16_BITS, 0), asset()),
         "song_stop" => new(SequenceOp.song),
         "song_fade" => new(SequenceOp.song_fade, 0, frames()),
         "sfx" => new(SequenceOp.sfx, 0, 0, asset()),
         "jump" => new(SequenceOp.jump),
         "if" => new(SequenceOp.@if, (uint)owner.condition(c.get("cond"), where), 0, is_on(c, "not", false) ? 1u : 0),
         "repeat" => new(SequenceOp.repeat, 0, number("count", U16_BITS)),
         "for_each" => new(SequenceOp.for_each, (uint)owner.list(c.get("list"), where), number("max", U16_BITS, 0)),
         "goto" => new(SequenceOp.@goto, (uint)owner.target(c.get("to"), where)),
         _ => throw new ManifestError($"{where}: unhandled op {op}"),
      };
   }

   private static bool is_on(JsonObject command, string key, bool missing = true)
   {
      return PythonValues.is_true(command.get(key, missing));
   }

   private static uint rectangle(JsonObject command, string where)
   {
      return SequenceValues.packed(command, where, "x0", "y0", "x1", "y1");
   }

   private SequenceCommand wait_for(JsonObject command, string where)
   {
      int what = SequenceValues.place_of(wait_kinds, command.get("what"));

      if (what < 0)
      {
         throw new ManifestError(
            $"{where}: wait_for 'what' must be one of {JsonText.repr(new JsonArray(wait_kinds))}");
      }

      uint wanted = wait_kinds[what] switch
      {
         "sprite" => owner.sprite_slot(command.get("slot"), where),
         "input" => SequenceValues.key_mask(command.get("keys"), where) is uint keys and not 0 ? keys
            : throw new ManifestError($"{where}: wait_for input needs keys"),
         "song_frame" => SequenceValues.unsigned(command.get("frame"), U16_BITS, where, "frame"),
         "cond" => (uint)owner.condition(command.get("cond"), where),
         _ => 0,
      };
      return new SequenceCommand(SequenceOp.wait_for, (uint)what, wanted);
   }

   private static SequenceCommand fade(JsonObject command, string where)
   {
      (object? direction, object? color) = (command.get("dir"), command.get("color", "black"));

      if (direction is not ("in" or "out") || color is not ("black" or "white"))
      {
         throw new ManifestError($"{where}: fade needs dir in|out and color black|white");
      }

      return new SequenceCommand(SequenceOp.fade,
                                 (direction is "in" ? FADE_IN : 0) | (color is "white" ? FADE_WHITE : 0),
                                 SequenceValues.unsigned(command.get("frames", 0L), U16_BITS, where, "frames"));
   }

   private static uint video_mode(JsonObject command, string where)
   {
      return command.get("mode") is long mode and >= 0 and <= LAST_VIDEO_MODE ? (uint)mode
         : throw new ManifestError($"{where}: video mode must be 0, 1 or 2 (C-01d)");
   }

   private static uint weights(JsonObject command, long? missing, string where)
   {
      uint source = SequenceValues.unsigned(command.get("src", missing), WEIGHT_BITS, where, "src");
      uint target = SequenceValues.unsigned(command.get("tgt", missing), WEIGHT_BITS, where, "tgt");
      return source <= MAX_WEIGHT && target <= MAX_WEIGHT ? source | target << U8_BITS
         : throw new ManifestError($"{where}: blend weights are 0..{MAX_WEIGHT}");
   }

   private static SequenceCommand blend(JsonObject command, string where)
   {
      int mode = SequenceValues.place_of(blend_modes, command.get("mode"));

      if (mode < 0)
      {
         throw new ManifestError($"{where}: blend mode must be one of {JsonText.repr(new JsonArray(blend_modes))}");
      }

      uint both = weights(command, 0, where);
      return new SequenceCommand(SequenceOp.blend, (uint)mode, both,
                                 SequenceValues.layer_mask(command.get("src_layers"), where) |
                                 SequenceValues.layer_mask(command.get("tgt_layers"), where) << U8_BITS);
   }

   private SequenceCommand affine(JsonObject command, string where)
   {
      uint slot = owner.sprite_slot(command.get("slot"), where, true);
      double scale = SequenceValues.rounded(
         PythonValues.real(command.get("scale", 1.0)) * SCALE_ONE, where);

      if (scale is < 0 or > ushort.MaxValue)
      {
         throw new ManifestError($"{where}: scale out of range");
      }

      double angle = SequenceValues.rounded(
         PythonValues.real(command.get("angle", 0L)) / TURN_DEGREES * TURN_UNITS, where);

      if (angle is < 0 or > ushort.MaxValue)
      {
         throw new ManifestError($"{where}: angle must be 0 <= degrees < 360");
      }

      uint frames = SequenceValues.unsigned(command.get("frames", 0L), U16_BITS, where, "frames");
      return new SequenceCommand(SequenceOp.spr_affine, slot, (uint)scale, (uint)angle | frames << U16_BITS);
   }

   private static SequenceCommand start_or_stop(SequenceOp op, JsonObject command, string key, int bits, string where)
   {
      bool starts = is_on(command, "on");

      if (starts && !command.ContainsKey("asset"))
      {
         throw new ManifestError($"{where}: {op} start needs an asset");
      }

      uint first = SequenceValues.unsigned(command.get(key), bits, where, key);
      return new SequenceCommand(op, first, starts ? 1u : 0, starts ? AssetInput.key_of(command.get("asset"), where)
                                 : 0);
   }

   private static IEnumerable<SequenceCommand> palette_fade(JsonObject command, string where)
   {
      uint amount = SequenceValues.unsigned(command.get("amount"), WEIGHT_BITS, where, "amount");

      if (amount > MAX_AMOUNT)
      {
         throw new ManifestError($"{where}: amount is 0..{MAX_AMOUNT} (0 = original colors)");
      }

      uint color = SequenceValues.color(command.get("color", "#000000"), where);
      uint frames = SequenceValues.unsigned(command.get("frames", 0L), U16_BITS, where, "frames");
      return
      [
         new SequenceCommand(SequenceOp.pal_fade_color, 0, color),
         new SequenceCommand(SequenceOp.pal_fade, amount, frames,
                             SequenceValues.palette_mask(command.get("palettes"), where)),
      ];
   }

   private SequenceCommand text(JsonObject command, string where)
   {
      int target = SequenceValues.place_of(text_targets, command.get("target", "box"));
      int align = SequenceValues.place_of(aligns, command.get("align", "left"));

      if (target < 0 || align < 0)
      {
         throw new ManifestError($"{where}: text target must be {JsonText.repr(new JsonArray(text_targets))}, " +
                                 $"align {JsonText.repr(new JsonArray(aligns))}");
      }

      int glyphs = page.font_span().count;

      if (text_targets[target] == BG3 && glyphs > TextCodes.BG3_MAX_FONT_GLYPHS)
      {
         throw new ManifestError($"{where}: text on bg3 needs a font of at most {TextCodes.BG3_MAX_FONT_GLYPHS} " +
                                 $"glyphs; code page {JsonText.repr(page.id)} has {glyphs} (use bg0-bg2 or the box)");
      }

      uint typed = is_on(command, "typed", false) ? 1u : 0;
      uint x = SequenceValues.unsigned(command.get("x", 0L), U8_BITS, where, "x");
      uint y = SequenceValues.unsigned(command.get("y", 0L), U8_BITS, where, "y");
      return new SequenceCommand(SequenceOp.text, (uint)(target | align << ALIGN_SHIFT) | typed << TYPED_SHIFT,
                                 x | y << U8_BITS, AssetInput.key_of(command.get("asset"), where));
   }

   private static uint text_target(JsonObject command, string where)
   {
      int target = SequenceValues.place_of(text_targets, command.get("target", "box"));
      return target >= 0 ? (uint)target : throw new ManifestError(
         $"{where}: text target must be one of {JsonText.repr(new JsonArray(text_targets))}");
   }
}
