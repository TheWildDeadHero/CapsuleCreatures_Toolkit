using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Battles.Previews;

/// <summary>Where a presenter is at a frame.</summary>
/// <param name="frame">The frame.</param>
/// <param name="x">Its left edge.</param>
/// <param name="y">Its top edge.</param>
/// <param name="weight">How visible it is, up to <see cref="PresenterPreview.OPAQUE"/>.</param>
internal readonly record struct PresenterPlace(int frame, int x, int y, int weight);

/// <summary>What happens before a battle against a party, in words and frame by frame.</summary>
internal static class PresenterPreview
{
   public const int FOE_SIDE = 1;
   public const int SCREEN_WIDTH = 240;
   public const int SCREEN_HEIGHT = 160;
   public const int OPAQUE = 16;
   public const string ENTER = "enter";
   public const string EXIT = "exit";
   public const string RETURN = "return";
   private const string STAY = "stay";
   private const string SEQUENCE = "sequence";
   private const string SLIDE = "slide";
   private const string NONE = "none";
   private const string SIDE = "side";
   private const string CHALLENGE = "party_challenge";
   private const string AFTER_INTRO = "after_intro";

   /// <summary>The moments a presenter moves.</summary>
   public static readonly IReadOnlyList<string> CUES = [ENTER, EXIT, RETURN];

   /// <summary>Where a side's presenters stand.</summary>
   public static (long x, long y) stand(BattleProject project, string? format = null, int side = FOE_SIDE)
   {
      List<JsonObject> formats = [.. project.data_of(Formats.KEY).objects(Formats.KEY)];

      if (formats.Count == 0)
      {
         throw new DocumentError("there is no format");
      }

      JsonObject one = format is null ? formats[0] : BattleEntries.entry(project, BattleKinds.FORMATS, format);
      JsonArray sides = one.array("sides") ?? [];

      if (side < 0 || side >= sides.Count)
      {
         throw new DocumentError($"format {one.text(Given.NAME)} has no side {side}");
      }

      object? place = one.array("stands") is JsonArray stands && side < stands.Count ? stands[side]
         : one.array("layout")?.ElementAtOrDefault(sides[side] is JsonArray { Count: > 0 } own && own[0] is long first
                                                      ? (int)first : 0);
      return Given.is_pair(place, out long x, out long y) ? (x, y)
         : throw new DocumentError($"format {one.text(Given.NAME)} has no place for side {side}");
   }

   /// <summary>A presenter's text with the game's words and the party's name.</summary>
   public static string text_of(BattleProject project, string text, string party)
   {
      JsonObject words = new(Terms.all(project).Select(one => KeyValuePair.Create(one.Key, (object?)new JsonObject
      {
         ["one"] = one.Value.one, ["many"] = one.Value.many,
      })));

      try
      {
         return CodePage.expand_terms(text, "text", words).Replace("{party}", party, StringComparison.Ordinal);
      }
      catch (Compilers.ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   /// <summary>What a party's presenters do and say before the battle, line by line.</summary>
   public static List<string> intro(BattleProject project, string party, string? format = null, int side = FOE_SIDE)
   {
      JsonObject one = BattleEntries.entry(project, BattleKinds.PARTIES, party);
      (long x, long y) = stand(project, format, side);
      List<JsonObject> shown = one.texts(PartyEdits.PRESENTERS)
         .Select(name => BattleEntries.entry(project, BattleKinds.PRESENTERS, name)).ToList();
      List<string> lines = [$"{party} (side {side}, presenters stand at {x}, {y})"];

      foreach (JsonObject presenter in shown)
      {
         Given.is_pair(presenter.get("at"), out long dx, out long dy);
         lines.Add($"  {presenter.text(Given.NAME)} enters ({motion_text(presenter.child(ENTER), true)}) at " +
                   $"{x + dx}, " +
                   $"{y + dy} [{presenter.text("sprite") ?? "no sprite: text only"}]");
      }

      List<string> said = shown.Where(presenter => Given.is_filled(presenter.text("intro"))).Select(
         presenter => $"  {presenter.text(Given.NAME)}: {text_of(project, presenter.text("intro")!, party)}").ToList();
      string challenge = Messages.given(project).text(CHALLENGE) ?? "";
      lines.AddRange(said.Count > 0 || challenge.Length == 0 ? said : [$"  {text_of(project, challenge, party)}"]);
      List<string> later = [];

      foreach (JsonObject presenter in shown)
      {
         JsonObject leaves = presenter.child(EXIT) ?? [];
         string name = presenter.text(Given.NAME)!;
         string how = motion_text(leaves, false);
         bool is_early = leaves.text("style") != STAY && leaves.text("when") == AFTER_INTRO;
         (is_early ? lines : later).Add(leaves.text("style") == STAY ? $"  {name} stays"
                                           : is_early ? $"  {name} leaves after the intro ({how})"
                                           : $"  {name} leaves before the first send-out ({how})");
      }

      return [.. lines, .. later];
   }

   /// <summary>Where a presenter is, frame by frame.</summary>
   /// <param name="battle">The compiled battle.</param>
   /// <param name="presenter">The presenter.</param>
   /// <param name="format">The format, or null for the first.</param>
   /// <param name="side">Its side.</param>
   /// <param name="cue">One of <see cref="CUES"/>.</param>
   /// <param name="size">Its sprite's size.</param>
   public static List<PresenterPlace> track(BattleInfo battle, string presenter, string? format = null,
                                            int side = FOE_SIDE, string cue = ENTER, (int w, int h) size = default)
   {
      PresenterInfo one = battle.presenters.FirstOrDefault(given => given.name == presenter) ??
                          throw new DocumentError($"no presenter {JsonText.repr(presenter)}");
      int number = format is null ? 0 : battle.names[BattleKinds.FORMATS].ToList().IndexOf(format);
      FormatInfo place = number >= 0 ? battle.formats[number]
         : throw new DocumentError($"no format {JsonText.repr(format)}");

      if (side < 0 || side >= place.sides)
      {
         throw new DocumentError($"the format has sides 0 to {place.sides - 1}");
      }

      bool has_sprite = one.sprite != 0;
      (int w, int h) = has_sprite ? size : (0, 0);
      bool leaves = cue == EXIT;
      PresenterMotion motion = leaves ? one.exit : one.enter;
      string style = PresenterCompiler.MOTIONS[motion.style];
      int x = place.stands[side].x + one.x - (w / 2);
      int y = place.stands[side].y + one.y - (h / 2);
      PresenterPlace end = new(motion.frames, x, y, leaves || !has_sprite ? 0 : OPAQUE);

      if (!has_sprite || style is NONE or STAY || motion.frames == 0)
      {
         return [new PresenterPlace(0, x, y, has_sprite && (!leaves || style == STAY) ? OPAQUE : 0)];
      }

      return style == SEQUENCE ? [new PresenterPlace(0, x, y, 0), end with { frame = 1 }]
         : style == SLIDE ? [.. slide(motion, (x, y), (w, h), leaves), end]
         : [.. Enumerable.Range(0, motion.frames).Select(f => new PresenterPlace(
                 f, x, y, leaves ? OPAQUE - (OPAQUE * f / motion.frames) : OPAQUE * f / motion.frames)), end];
   }

   private static IEnumerable<PresenterPlace> slide(PresenterMotion motion, (int x, int y) at, (int w, int h) size,
                                                    bool leaves)
   {
      string edge = PresenterCompiler.EDGES[motion.edge];
      edge = edge != SIDE ? edge : at.x + (size.w / 2) < SCREEN_WIDTH / 2 ? "left" : "right";
      (int x, int y) outside = edge switch
      {
         "left" => (-size.w, at.y), "right" => (SCREEN_WIDTH, at.y), "top" => (at.x, -size.h),
            _ => (at.x, SCREEN_HEIGHT),
      };
      ((int x, int y) from, (int x, int y) to) = leaves ? (at, outside) : (outside, at);
      return Enumerable.Range(0, motion.frames).Select(f => new PresenterPlace(
         f, from.x + ((to.x - from.x) * f / motion.frames), from.y + ((to.y - from.y) * f / motion.frames), OPAQUE));
   }

   private static string motion_text(JsonObject? motion, bool enters)
   {
      string style = motion?.text("style") ?? PresenterCompiler.MOTIONS[0];
      string frames = StructureWords.shown(motion?.get("frames") ?? (long)PresenterCompiler.DEFAULT_FRAMES);
      return style switch
      {
         NONE => "at once",
         STAY => style,
         SEQUENCE => $"sequence {motion?.text(SEQUENCE)}, {frames} frames",
         SLIDE => $"slide {(enters ? "from" : "to")} {motion?.text("from") ?? PresenterCompiler.EDGES[0]}, {frames} " +
                  $"frames",
         _ => $"{style}, {frames} frames",
      };
   }
}
