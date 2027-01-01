using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Previews;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>Who shows a party: a picture, how it enters and leaves, and what it says.</summary>
internal sealed class PresentersPanel : EntryPanel
{
   private const string AT = "at";
   private const string STYLE = "style";
   private const string FRAMES = "frames";
   private const string FROM = "from";
   private const string WHEN = "when";
   private const string SEQUENCE = "sequence";
   private const string SLIDE = "slide";
   private const string STAY = "stay";
   private const string NONE = "none";
   private const string NO_PARTY = "(party)";

   private readonly PresenterStage stage;

   /// <summary>Makes the panel.</summary>
   public PresentersPanel(BattlePage page) : base(page, BattleKinds.PRESENTERS) => stage = new PresenterStage(this);

   /// <inheritdoc/>
   public override string id => "presenters";

   /// <inheritdoc/>
   public override string title => "Presenters";

   /// <inheritdoc/>
   public override void stop()
   {
      stage.stop();
      base.stop();
   }

   /// <inheritdoc/>
   protected override Node form(BattleProject battle, string name, JsonObject entry)
   {
      Given.is_pair(entry.get(AT), out long x, out long y);
      List<string> parties = battle.battle.data.objects(BattleKinds.PARTIES)
         .Where(party => party.texts(PartyEdits.PRESENTERS).Contains(name))
         .Select(party => party.text(Given.NAME) ?? "").ToList();
      string many = word("party", true);
      return Fields.column(
         Fields.row(
            Fields.optional_choice("Sprite", PresenterSprites.of(battle).Keys.Order(StringComparer.Ordinal),
                                   entry.text("sprite"), sprite => set("sprite", sprite)),
            Fields.number("Offset from the stand: x", x, sbyte.MinValue, sbyte.MaxValue, value => put_at(value, y)),
            Fields.number("y", y, sbyte.MinValue, sbyte.MaxValue, value => put_at(x, value)),
            new Check("comes back when its party is defeated or wins", entry.get("returns") is true,
                      is_on => set("returns", is_on ? true : null, "Set returns"))),
         motion(battle, entry, PresenterPreview.ENTER, "Entrance"),
         motion(battle, entry, PresenterPreview.EXIT, "Exit"),
         Fields.group($"Texts ({{party}}: the {word("party")}'s name; {{@concept}}: a term)",
                      PresenterCompiler.TEXTS.SelectMany(key => text(battle, entry, key, parties))),
         Fields.note(parties.Count > 0 ? $"Shown by: {string.Join(", ", parties)}"
                        : $"No {many.ToLowerInvariant()} show it yet (attach it on the {many} tab)."),
         stage.node(battle, name, entry));
   }

   private void put_at(long x, long y)
   {
      set(AT, x == 0 && y == 0 ? null : new JsonArray([x, y]), "Set offset");
   }

   private IEnumerable<Node?> text(BattleProject battle, JsonObject entry, string key, List<string> parties)
   {
      string? now = entry.text(key);
      string? problem = null;
      string? shown = null;

      if (now is not null)
      {
         try
         {
            battle.texts().term_text(now, "text", "party");
            shown = PresenterPreview.text_of(battle, now, parties.FirstOrDefault() ?? NO_PARTY);
         }
         catch (Exception error) when (error is ManifestError or DocumentError)
         {
            problem = error.Message;
         }
      }

      yield return new TextField(char.ToUpperInvariant(key[0]) + key[1..], now ?? "",
                                 given => set(key, given.Length > 0 ? given : null, $"Set {key} text"))
      {
         placeholder = "(none)", problem = problem,
      };
      yield return shown is null ? null : Fields.note($"Reads: {shown}");
   }

   private Group motion(BattleProject battle, JsonObject entry, string kind, string heading)
   {
      bool is_exit = kind == PresenterPreview.EXIT;
      JsonObject now = entry.child(kind) ?? [];
      string style = now.text(STYLE) ?? PresenterCompiler.MOTIONS[0];
      return Fields.group(heading, Fields.row(
         Fields.choice("Style", PresenterCompiler.MOTIONS.Where(one => is_exit || one != STAY), style,
                       value => put(STYLE, value)),
         style is NONE or STAY or SEQUENCE ? null
            : Fields.number("Frames", now.get(FRAMES, (long)PresenterCompiler.DEFAULT_FRAMES), 1, Checks.U8_MAX,
                            value => put(FRAMES, value)),
         style != SLIDE ? null
            : Fields.choice(is_exit ? "Slide to" : "Slide from", PresenterCompiler.EDGES,
                            now.text(FROM) ?? PresenterCompiler.EDGES[0], value => put(FROM, value)),
         !is_exit || style == STAY ? null
            : Fields.choice("Leaves", PresenterCompiler.EXIT_WHEN, now.text(WHEN) ?? PresenterCompiler.EXIT_WHEN[0],
                            value => put(WHEN, value)),
         style != SEQUENCE ? null
            : Fields.text("Sequence", now.get(SEQUENCE), value => put(SEQUENCE, value?.Trim())),
         style != SEQUENCE ? null : new Button("Choose...", choose)
         {
            tip = "Pick a sequence file (capsule.sequence/1); it is stored relative to the battle data",
         }));

      void put(string key, object? value) => set_motion(kind, key, value);

      void choose() => start(async () =>
      {
         string folder = Path.GetDirectoryName(battle.battle.path)!;

         if (await host.open_file(new FileQuestion("Presenter sequence", ".json")
             {
                folder = folder,
             }) is string path)
         {
            put(SEQUENCE, Path.GetRelativePath(folder, path).Replace('\\', '/'));
         }
      });
   }

   private void set_motion(string kind, string key, object? value)
   {
      JsonObject now = JsonValues.copy_object(
         BattleEntries.entry(project, BattleKinds.PRESENTERS, entries.selected(project)!).child(kind) ?? []);
      now.put(key, value);
      string? style = now.text(STYLE);
      List<string> unused = [];

      if (style is NONE or STAY)
      {
         unused.AddRange([FRAMES, FROM, SEQUENCE]);
      }

      if (style != SEQUENCE)
      {
         unused.Add(SEQUENCE);
      }

      if (style != SLIDE)
      {
         unused.Add(FROM);
      }

      if (style == STAY)
      {
         unused.Add(WHEN);
      }

      foreach (string one in unused)
      {
         now.Remove(one);
      }

      set(kind, now.Count > 0 ? now : null, kind == PresenterPreview.ENTER ? "Set entrance" : "Set exit");
   }
}
