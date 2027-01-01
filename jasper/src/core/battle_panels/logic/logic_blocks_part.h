/// @file
/// The statements of an owner's effect logic as a tree, with a list of statements to put in.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/logic/logic_fields_part.h"
#include "battles/logic/node_path.h"
#include "battles/logic/statement_palette.h"

namespace jasper::battle_edits::views
{

class LogicBlocksPart
{
public:
   explicit LogicBlocksPart(EffectsPanel& panel);

   /// Forgets what was typed but not taken.
   void forget();

   Node node(const BattleProject& battle);

private:
   /// A block and a place in it; nothing for its end.
   using Place = std::pair<NodePath, std::optional<int>>;

   Node statements(bool is_statement);
   Node palette();
   void insert(const std::string& id);

   /// Where a new statement goes, or nothing.
   std::optional<Place> target() const;

   void move(int by);
   void remove();
   void drop(const std::string& id, const std::string& onto, bool is_before);

   /// The block inside a handler or a statement that has one; the path itself for a block.
   NodePath block_of(const NodePath& path) const;

   EffectsPanel& panel_;
   LogicFieldsPart fields_;
   std::vector<StatementTemplate> templates_;
   std::string template_;   ///< The chosen one's id.
};

} // namespace jasper::battle_edits::views
