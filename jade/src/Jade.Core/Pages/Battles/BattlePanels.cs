using Jade.Core.Pages.Battles.Content;
using Jade.Core.Pages.Battles.Logic;
using Jade.Core.Pages.Battles.Structure;

namespace Jade.Core.Pages.Battles;

/// <summary>The panels of the battle page, in the order of its navigator.</summary>
internal static class BattlePanels
{
   /// <summary>What the game has: species, moves, items, parties.</summary>
   public static List<BattlePanel> content(BattlePage page) =>
   [
      new SpeciesPanel(page), new MovesPanel(page), new TypesPanel(page), new PartiesPanel(page),
      new PresentersPanel(page), new PassivesItemsPanel(page), new MessagesPanel(page), new DataPanel(page),
      new TestSavePanel(page),
   ];

   /// <summary>How the game's battles work.</summary>
   public static List<BattlePanel> structure(BattlePage page) =>
   [
      new RecordPanel(page), new StatsPanel(page), new ResourcesPanel(page), new PassiveSlotsPanel(page),
      new SpeciesFieldsPanel(page), new PocketsPanel(page), new RecruitPanel(page), new ContextPanel(page),
      new UnownedRollPanel(page), new StoragePanel(page), new StagesPanel(page),
      new CategoriesPanel(page), new ChartPanel(page), new FlagsPanel(page), new ConditionsPanel(page),
      new DelayedHitsPanel(page), new FormatsPanel(page), new TurnPanel(page), new ProgressionPanel(page),
      new GrowthPanel(page), new FieldEffectsPanel(page), new EncounterRulesPanel(page),
      new FieldActionsPanel(page), new CombinationPanel(page), new StepEffectsPanel(page), new NurseryPanel(page),
      new CallsPanel(page),
      new TermsPanel(page), new CodePagePanel(page),
   ];

   /// <summary>What happens in battle: effects, formulas, pipelines, foes' choices and trials.</summary>
   public static List<BattlePanel> logic(BattlePage page) =>
   [
      new EffectsPanel(page), new FormulasPanel(page), new PipelinesPanel(page), new AiPanel(page),
      new BenchPanel(page),
   ];
}
