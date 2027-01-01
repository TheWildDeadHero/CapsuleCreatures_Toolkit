using Jade.Core.Compilers.Sequences;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>How a presenter comes or goes.</summary>
/// <param name="style">The number of the motion.</param>
/// <param name="frames">Its frames.</param>
/// <param name="edge">The number of the edge it uses.</param>
/// <param name="after_intro">Whether it goes right after the introduction.</param>
/// <param name="sequence">The C++ of its sequence, or null.</param>
/// <param name="symbol">The sequence's name.</param>
internal sealed record PresenterMotion(int style, int frames, int edge, bool after_intro, string? sequence,
                                       string symbol);

/// <summary>Someone who presents a party.</summary>
/// <param name="name">Its name.</param>
/// <param name="sprite">Its picture.</param>
/// <param name="x">Its place across.</param>
/// <param name="y">Its place down.</param>
/// <param name="enter">How it comes.</param>
/// <param name="exit">How it goes.</param>
/// <param name="flags">Its switches, a bit each.</param>
/// <param name="texts">Its texts.</param>
internal sealed record PresenterInfo(string name, uint sprite, int x, int y, PresenterMotion enter,
                                     PresenterMotion exit,
                                     int flags, IReadOnlyList<List<int>?> texts);

/// <summary>Compiles the presenters of a battle.</summary>
/// <param name="folder">The folder of the battle.</param>
/// <param name="page">The game's code page.</param>
/// <param name="files">Gets the files that are read.</param>
/// <param name="texts">Encodes their texts.</param>
internal sealed class PresenterCompiler(string folder, CodePage page, List<string> files, BattleTexts texts)
{
   /// <summary>The frames of a motion where nothing is said.</summary>
   public const int DEFAULT_FRAMES = 24;

   private const string SEQUENCE = "sequence";
   private const string PRAGMA = "#pragma once";
   private const int STAGE_FLAGS = 2;
   private const uint RESETS_VISUALS = 1;
   private const string STAY = "stay";
   private const string NONE_MOTION = "none";

   private static readonly HashSet<SequenceOp> sprite_ops =
   [
      SequenceOp.spr_load, SequenceOp.spr_show, SequenceOp.spr_pos, SequenceOp.spr_move, SequenceOp.spr_anim,
      SequenceOp.spr_obj_window, SequenceOp.spr_affine, SequenceOp.spr_blend,
   ];

   private static readonly HashSet<SequenceOp> sequence_ops =
   [
      .. sprite_ops, SequenceOp.end, SequenceOp.wait, SequenceOp.wait_for, SequenceOp.blend, SequenceOp.blend_ramp,
      SequenceOp.song, SequenceOp.song_fade, SequenceOp.sfx, SequenceOp.jump, SequenceOp.repeat, SequenceOp.next,
      SequenceOp.@goto,
   ];

   /// <summary>The sprite slots a presenter's sequence can use.</summary>
   private static readonly IReadOnlyList<uint> SPRITE_SLOTS = [14, 15];

   /// <summary>The motions.</summary>
   public static readonly IReadOnlyList<string> MOTIONS = [NONE_MOTION, "slide", "fade", SEQUENCE, STAY];

   /// <summary>The edges a motion can use.</summary>
   public static readonly IReadOnlyList<string> EDGES = ["side", "left", "right", "top", "bottom"];

   /// <summary>When a presenter goes.</summary>
   public static readonly IReadOnlyList<string> EXIT_WHEN = ["send_out", "after_intro"];

   /// <summary>The texts of a presenter.</summary>
   public static readonly IReadOnlyList<string> TEXTS = ["intro", "defeat", "victory"];

   private static readonly HashSet<string> enter_keys = ["style", "frames", "from", SEQUENCE];
   private static readonly HashSet<string> exit_keys = [.. enter_keys, "when"];
   private static readonly HashSet<string> presenter_keys =
      ["name", "sprite", "at", "enter", "exit", "returns", .. TEXTS];

   /// <summary>Compiles the presenters.</summary>
   public List<PresenterInfo> compile(JsonArray entries, string where)
   {
      return entries.Select((entry, i) => compile(
         entry, i, $"{where}: presenters[{i}] ({shown(((JsonObject)entry!).get("name"))})")).ToList();
   }

   private PresenterInfo compile(object? value, int index, string place)
   {
      JsonObject given = check_keys(value, presenter_keys, place);
      object? sprite = given.get("sprite");

      if (sprite is not (null or string) || (sprite is string key
                                             && !key.StartsWith("sprite:", StringComparison.Ordinal)))
      {
         throw new ManifestError($"{place}.sprite: a sprite asset key (\"sprite:NAME\")");
      }

      if (given.get("at", new JsonArray([0L, 0L])) is not JsonArray { Count: PAIR } at)
      {
         throw new ManifestError($"{place}.at: [dx, dy]");
      }

      List<int> spot = at.Select(one => integer(one, sbyte.MinValue, sbyte.MaxValue, $"{place}.at")).ToList();
      PresenterMotion enter = motion(given.get("enter"), true, $"{place}.enter", $"kBattlePresenter{index}Enter");
      PresenterMotion exit = motion(given.get("exit"), false, $"{place}.exit", $"kBattlePresenter{index}Exit");
      bool returns = flag(given, "returns", false, place);
      int flags = (exit.after_intro ? 1 : 0) | (MOTIONS[exit.style] == STAY ? 2 : 0) | (returns ? 4 : 0);
      List<List<int>?> own = TEXTS.Select(
         text => given.ContainsKey(text) ? texts.term_text(given[text], $"{place}.{text}", "party") : null).ToList();
      return new PresenterInfo((string)given["name"]!, sprite is null ? 0 : asset_key(sprite, $"{place}.sprite"),
                               spot[0],
                               spot[1], enter, exit, flags, own);
   }

   private PresenterMotion motion(object? value, bool is_enter, string place, string symbol)
   {
      JsonObject given = check_keys(value ?? new JsonObject(), is_enter ? enter_keys : exit_keys, place);
      string style = one_of(given.get("style", NONE_MOTION),
                            is_enter ? MOTIONS.Where(name => name != STAY).ToList() : MOTIONS, $"{place}.style");
      bool still = style is NONE_MOTION or STAY;
      int frames = integer(given.get("frames", still ? 0L : DEFAULT_FRAMES), still ? 0 : 1, still ? 0 : U8_MAX,
                           $"{place}.frames");
      int edge = position(EDGES, one_of(given.get("from", EDGES[0]), EDGES, $"{place}.from"));
      string when = one_of(given.get("when", EXIT_WHEN[0]), EXIT_WHEN, $"{place}.when");

      if (style == SEQUENCE != given.ContainsKey(SEQUENCE))
      {
         throw new ManifestError($"{place}: the sequence style needs a sequence (and only it takes one)");
      }

      return new PresenterMotion(position(MOTIONS, style), frames, edge, when == EXIT_WHEN[1],
                                 style == SEQUENCE ? sequence(given[SEQUENCE], symbol, place) : null, symbol);
   }

   private string sequence(object? value, string symbol, string place)
   {
      if (value is not string { Length: > 0 } name)
      {
         throw new ManifestError($"{place}.sequence: a path");
      }

      string path = Path.GetFullPath(Path.Combine(folder, name));
      files.Add(path);
      return compile_sequence(path, symbol, place);
   }

   /// <summary>Compiles a presenter's sequence, which may only move the presenter's own sprites.</summary>
   private string compile_sequence(string path, string symbol, string place)
   {
      string where = $"{place}: {Path.GetFileName(path)}";
      CompiledSequence sequence;

      try
      {
         sequence = SequenceCompiler.compile(ManifestFiles.json(path) as JsonObject ??
                                             throw new ManifestError("a sequence is an object"), page: page);
      }
      catch (UnreadableFile error)
      {
         throw new ManifestError(error.is_refused ? $"{place}: cannot read {path}: {error.reason}"
                                    : $"{where}: invalid JSON ({error.reason})");
      }
      catch (ManifestError error)
      {
         throw new ManifestError($"{where} does not compile: {error.Message}");
      }

      foreach (SequenceCommand command in sequence.commands)
      {
         if (!sequence_ops.Contains(command.op))
         {
            throw new ManifestError($"{where}: {command.op} is not allowed in a presenter sequence (allowed: " +
                                    $"{string.Join(", ", sequence_ops.Select(op => op.ToString())
                                       .Order(StringComparer.Ordinal))})");
         }

         if (sprite_ops.Contains(command.op) && !SPRITE_SLOTS.Contains(command.a))
         {
            throw new ManifestError($"{where}: sprite slot {command.a}: presenter sequences use slots " +
                                    string.Join(" and ", SPRITE_SLOTS));
         }
      }

      if (sequence.stages.Any(stage => (stage.values[STAGE_FLAGS] & RESETS_VISUALS) != 0))
      {
         throw new ManifestError($"{where}: a presenter sequence may not reset the visuals");
      }

      // It is put into the battle's own source: the guard of a file does not belong there.
      return string.Join('\n', SequenceSource.write(sequence, symbol).TrimEnd('\n').Split('\n')
                                             .Where(line => line.Trim() != PRAGMA));
   }
}
