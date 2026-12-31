using System.Buffers.Binary;

namespace Jade.Core.Compilers.Sequences;

/// <summary>The commands of a sequence, in the order of the engine's numbers.</summary>
public enum SequenceOp
{
   /// <summary>Ends the track.</summary>
   end,

   /// <summary>Waits some frames.</summary>
   wait,

   /// <summary>Waits for something to happen.</summary>
   wait_for,

   /// <summary>Fades the screen.</summary>
   fade,

   /// <summary>Chooses the video mode.</summary>
   video_mode,

   /// <summary>Loads a background.</summary>
   bg_load,

   /// <summary>Shows or hides a layer.</summary>
   bg_show,

   /// <summary>Places a layer.</summary>
   bg_pos,

   /// <summary>Scrolls a layer.</summary>
   bg_scroll,

   /// <summary>Sets the blending.</summary>
   blend,

   /// <summary>Changes the blending over time.</summary>
   blend_ramp,

   /// <summary>Loads a sprite.</summary>
   spr_load,

   /// <summary>Shows or hides a sprite.</summary>
   spr_show,

   /// <summary>Places a sprite.</summary>
   spr_pos,

   /// <summary>Moves a sprite.</summary>
   spr_move,

   /// <summary>Starts a sprite's animation.</summary>
   spr_anim,

   /// <summary>Makes a sprite a window.</summary>
   spr_obj_window,

   /// <summary>Scales and turns a sprite.</summary>
   spr_affine,

   /// <summary>Blends a sprite.</summary>
   spr_blend,

   /// <summary>Starts or stops particles.</summary>
   emitter,

   /// <summary>Starts or stops a palette animation.</summary>
   pal_anim,

   /// <summary>The color of the palette fade that follows.</summary>
   pal_fade_color,

   /// <summary>Fades palettes.</summary>
   pal_fade,

   /// <summary>Starts or stops a scanline effect.</summary>
   scanline,

   /// <summary>Sets a window.</summary>
   window,

   /// <summary>Moves a window.</summary>
   window_move,

   /// <summary>Opens or closes the text box.</summary>
   text_box,

   /// <summary>Chooses the text style.</summary>
   text_style,

   /// <summary>Shows a text.</summary>
   text,

   /// <summary>Clears text.</summary>
   text_clear,

   /// <summary>Shows or hides a map.</summary>
   map_show,

   /// <summary>Places the map's camera.</summary>
   map_camera,

   /// <summary>Moves the map's camera.</summary>
   map_scroll,

   /// <summary>Starts or stops a song.</summary>
   song,

   /// <summary>Fades the song out.</summary>
   song_fade,

   /// <summary>Plays a sound.</summary>
   sfx,

   /// <summary>Goes to a label.</summary>
   jump,

   /// <summary>Goes to a label on a condition.</summary>
   @if,

   /// <summary>Repeats the commands up to next.</summary>
   repeat,

   /// <summary>Repeats the commands up to next for each entry of a list.</summary>
   for_each,

   /// <summary>Ends a loop's body.</summary>
   next,

   /// <summary>Goes to a stage or an exit.</summary>
   @goto,
}

/// <summary>A compiled command.</summary>
/// <param name="op">What it does.</param>
/// <param name="a">Its first operand, 8 bits.</param>
/// <param name="b">Its second, 16 bits.</param>
/// <param name="c">Its third, 32 bits.</param>
public readonly record struct SequenceCommand(SequenceOp op, uint a = 0, uint b = 0, uint c = 0);

/// <summary>Keys that leave a stage.</summary>
/// <param name="held">The keys held.</param>
/// <param name="pressed">The keys pressed.</param>
/// <param name="target">Where they lead.</param>
/// <param name="condition">The condition's number, 0 for none.</param>
public readonly record struct SequenceCombo(uint held, uint pressed, int target, int condition);

/// <summary>A compiled stage.</summary>
/// <param name="name">Its name.</param>
/// <param name="values">The fields of the engine's structure, in its order.</param>
public sealed record SequenceStage(string name, IReadOnlyList<uint> values);

/// <summary>A compiled sequence.</summary>
public sealed class CompiledSequence
{
   private const int TRACK_ENTRY_BYTES = 2;

   /// <summary>What the manifest calls it.</summary>
   public required string id { get; init; }

   /// <summary>Its exits.</summary>
   public required IReadOnlyList<string> exits { get; init; }

   /// <summary>Its conditions.</summary>
   public required IReadOnlyList<string> conditions { get; init; }

   /// <summary>Its lists.</summary>
   public required IReadOnlyList<string> lists { get; init; }

   /// <summary>The number of the first stage.</summary>
   public required int start { get; init; }

   /// <summary>The commands of all tracks.</summary>
   public List<SequenceCommand> commands { get; } = [];

   /// <summary>Where each track starts.</summary>
   public List<int> tracks { get; } = [];

   /// <summary>The stages.</summary>
   public List<SequenceStage> stages { get; } = [];

   /// <summary>The key combinations of all stages.</summary>
   public List<SequenceCombo> combos { get; } = [];

   /// <summary>What may be a mistake.</summary>
   public List<string> warnings { get; } = [];

   /// <summary>Most tracks of a stage.</summary>
   public int used_tracks { get; internal set; }

   /// <summary>Sprite slots used.</summary>
   public int used_sprites { get; internal set; }

   /// <summary>Sprite slots used by commands that scale or turn.</summary>
   public int used_affine { get; internal set; }

   /// <summary>Bytes of the ROM.</summary>
   public int rom_bytes
   {
      get
      {
         (byte[] command, byte[] stage, byte[] combo) = blobs();
         return command.Length + stage.Length + combo.Length + TRACK_ENTRY_BYTES * tracks.Count;
      }
   }

   /// <summary>How often each command is used.</summary>
   public OrderedDictionary<string, int> usage()
   {
      OrderedDictionary<string, int> counts = [];

      foreach (SequenceCommand command in commands)
      {
         string name = command.op.ToString();
         counts[name] = counts.GetValueOrDefault(name) + 1;
      }

      return counts;
   }

   /// <summary>The commands, stages and key combinations as the ROM holds them.</summary>
   public (byte[] commands, byte[] stages, byte[] combos) blobs()
   {
      return (commands.SelectMany(c => bytes([1, 1, 2, 4], [(uint)c.op, c.a, c.b, c.c])).ToArray(),
              stages.SelectMany(s => bytes([2, 1, 1, 2, 2, 1, 1, 1, 1, 1, 1, 2, 1, 1, 2], [.. s.values, 0])).ToArray(),
              combos.SelectMany(c => bytes([2, 2, 1, 1, 2], [c.held, c.pressed, (uint)c.target, (uint)c.condition, 0]))
                    .ToArray());
   }

   private static List<byte> bytes(int[] sizes, IReadOnlyList<uint> values)
   {
      List<byte> packed = [];
      Span<byte> four = stackalloc byte[sizeof(uint)];

      for (int i = 0; i < sizes.Length; i++)
      {
         BinaryPrimitives.WriteUInt32LittleEndian(four, values[i]);
         packed.AddRange(four[..sizes[i]]);
      }

      return packed;
   }
}
