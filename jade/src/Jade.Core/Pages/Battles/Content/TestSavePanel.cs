using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Documents;
using Jade.Core.Panels;
using Jade.Core.Saves;
using Jade.Core.Text;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>Saves to begin a play test with: a bag, boxes, step counters, nurseries and the game's own block.</summary>
internal sealed class TestSavePanel : BattlePanel
{
   private const string SUFFIX = ".sav";

   private readonly BagPart bag;
   private readonly BoxedPart boxes;
   private readonly KeptPart nursery;
   private readonly RowPart steps;
   private readonly GameBlockForm block;
   private Document? opened;
   private BattleProject? shown_project;

   /// <summary>Makes the panel.</summary>
   public TestSavePanel(BattlePage page) : base(page)
   {
      bag = new BagPart(this);
      boxes = new BoxedPart(this);
      nursery = new KeptPart(this);
      steps = new RowPart(this, "steps");
      block = new GameBlockForm(() => save);
   }

   /// <inheritdoc/>
   public override string id => "test_save";

   /// <inheritdoc/>
   public override string title => "Test save (Bag)";

   /// <summary>The open test save, or null.</summary>
   public Document? save
   {
      get
      {
         if (page.project is not BattleProject battle)
         {
            return null;
         }

         if (shown_project != battle)
         {
            shown_project = battle;
            show(null);
         }

         List<string> all = TestSaveFiles.all(battle);

         if (opened is null || !all.Contains(opened.path))
         {
            show(all.Count > 0 ? TestSaveFiles.open(all[0]) : null);
         }

         return opened;
      }
   }

   /// <inheritdoc/>
   protected override Document document => project.battle;

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [block];

   /// <summary>Changes the test save and writes its file; a refusal is shown.</summary>
   /// <returns>Whether it went through.</returns>
   public bool change(string label, Action<Document> make)
   {
      if (save is not Document now)
      {
         return false;
      }

      bool is_done = attempt(() => now.edit(label, () => make(now)));
      refresh();
      return is_done;
   }

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      Document? now;

      try
      {
         now = save;
      }
      catch (Exception error) when (error is IOException or System.Text.Json.JsonException)
      {
         return new Label(error.Message, TextStyle.Error) { selectable = true };
      }

      return new Scroll(new Column(
         files(battle, now),
         now is null ? new Label("No test save: New... makes one.") : verdict(battle, now),
         now is null ? null : bag.node(battle, now),
         now is null ? null : boxes.node(battle, now),
         now is null ? null : new Row(counters(battle, now), nursery.node(battle, now)) { wraps = true },
         now is null ? null : new Embedded(block) { key = block.id },
         shapes(battle)));
   }

   private Row files(BattleProject battle, Document? now)
   {
      List<string> all = TestSaveFiles.all(battle);
      return Fields.row(
         new Choice("Test save", all.Select(Path.GetFileNameWithoutExtension).ToList()!,
                    now is null ? -1 : all.IndexOf(now.path), index => attempt(() =>
                    {
                       show(TestSaveFiles.open(all[index]));
                       refresh();
                    })),
         new Button("New...", () => ask_name("New test save", "", name =>
         {
            attempt(() => show(TestSaveFiles.create(project, name)));
            refresh();
         })),
         new Button("Export...", () => start(export))
         {
            enabled = now is not null, tip = "Write the engine save image of this bag and its boxes",
         });
   }

   private static Label verdict(BattleProject battle, Document now)
   {
      List<string> problems = TestSaveFiles.problems(now, battle);
      return Fields.verdict(problems.Count > 0 ? string.Join("; ", problems) : null, "The bag fits the battle data.")
         with { key = "problems" };
   }

   private Group counters(BattleProject battle, Document now)
   {
      const int COUNTED = 1;
      Dictionary<string, long> given = SaveSteps.of(now);
      List<StepEffectRow> rows = StepEffects.rows(battle);
      return Fields.group(
         "Step counters (steps counted towards each step effect's next run)",
         steps.node(
            [new TableColumn("Step effect"), new TableColumn("Counted", CellKind.Text), new TableColumn("Every"),
             new TableColumn("Next run in")],
            rows.Select(IReadOnlyList<TableCell> (row) =>
            {
               long counted = given.GetValueOrDefault(row.name);
               return [row.name, Fields.shown(counted), Fields.shown(row.every),
                       Fields.shown(Math.Max(row.every - counted, 0))];
            }),
            new RowActions
            {
               commit = (row, column, text) =>
               {
                  if (column == COUNTED && Fields.typed(text) is long number)
                  {
                     change("Step counter", one => SaveSteps.set(one, project, rows[row].name, number));
                  }
               },
            }));
   }

   private Group shapes(BattleProject battle)
   {
      const string TITLE = "Save shapes (script banks)";

      if (battle.scripts_file is not string scripts)
      {
         return Fields.group(TITLE, new Label("(the game has no scripts manifest: no script banks in its save)"));
      }

      string shown;

      try
      {
         shown = string.Join('\n', SaveShapes.lines(scripts));
      }
      catch (Exception error) when (error is DocumentError or IOException or System.Text.Json.JsonException)
      {
         shown = error.Message;
      }

      return Fields.group(
         TITLE, new Label(shown, TextStyle.Mono) { selectable = true, key = "shapes" },
         new Button("Record shapes", () => attempt(() =>
         {
            int count = SaveShapes.record(scripts);
            refresh();
            report($"save history: {count} shapes added");
         }))
         {
            tip = "Add the shapes the save history lacks: older saves keep loading after flags or variables change",
         });
   }

   private async Task export()
   {
      if (save is Document now && await host.save_file(new FileQuestion("Export save image", SUFFIX, "*")
         { name = Path.GetFileNameWithoutExtension(now.path) + SUFFIX }) is string path)
      {
         byte[] image = TestSaveFiles.image(now, project);
         File.WriteAllBytes(path, image);
         report($"wrote {path} ({image.Length} B)");
      }
   }

   private void show(Document? next)
   {
      if (opened is not null)
      {
         opened.changed -= keep;
      }

      opened = next;

      if (next is not null)
      {
         next.changed += keep;
      }
   }

   // Writes every change at once, also those the game's block makes.
   private void keep()
   {
      if (opened is Document { dirty: true } now)
      {
         attempt(() => now.save());
         refresh();
      }
   }
}
