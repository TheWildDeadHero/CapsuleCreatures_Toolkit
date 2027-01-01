extension BattlePage
{
   /// The pages of the Structure group, in the navigator's order.
   static let STRUCTURE_PAGES: [BattlePanel.Type] =
   [
      RecordPanel.self, StatsPanel.self, ResourcesPanel.self, PassiveSlotsPanel.self, SpeciesFieldsPanel.self,
      PocketsPanel.self, RecruitPanel.self, BattleContextPanel.self, UnownedRollPanel.self, StoragePanel.self,
      StagesPanel.self, CategoriesPanel.self, TiersChartPanel.self, FlagsTagsPanel.self,
      ConditionsPanel.self, DelayedHitsPanel.self, FormatsPanel.self, TurnPanel.self, ProgressionPanel.self,
      TransformationPanel.self, FieldEffectsPanel.self, EncounterRulesPanel.self, FieldActionsPanel.self,
      StepEffectsPanel.self, CombinationPanel.self, NurseryPanel.self, CallsPanel.self, TermsPanel.self,
      CodePageLinkPanel.self,
   ]
}
