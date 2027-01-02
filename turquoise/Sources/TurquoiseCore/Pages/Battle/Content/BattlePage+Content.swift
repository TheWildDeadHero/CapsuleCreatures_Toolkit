extension BattlePage
{
   /// The pages of the Content group, in the navigator's order.
   static let CONTENT_PAGES: [BattlePanel.Type] = [SpeciesPanel.self, MovesPanel.self, TypesPanel.self,
                                                   PartiesPanel.self, PresentersPanel.self,
                                                   PassivesItemsPanel.self, TestSavePanel.self,
                                                   MessagesPanel.self, DataPanel.self]
}
