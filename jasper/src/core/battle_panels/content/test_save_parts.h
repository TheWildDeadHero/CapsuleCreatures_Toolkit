/// @file
/// The parts of the Test save panel: the bag, the boxes, the nurseries and the game's own block.
#pragma once

#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/row_part.h"
#include "battles/structure/pockets.h"
#include "battles/test_saves/saved_creature.h"

namespace jasper::battle_edits::views
{

/// Changes the test save shown. A refusal becomes a message.
using ChangeSave = std::function<void(const std::string& label, const std::function<void(Document&)>& change)>;

/// The items of each pocket.
class BagPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   BagPart(BattlePanel& panel, ChangeSave change);

   Node node(const BattleProject& battle, const Document& save);

private:
   std::vector<Node> buttons(const PocketRow& row, const std::vector<std::string>& items,
                             const std::vector<std::string>& held, std::optional<int> picked);

   BattlePanel& panel_;
   ChangeSave change_;
   RowPart slots_;
   std::string pocket_;
   std::string item_;
   int64_t count_ = 1;
};

/// The creatures in the storage boxes.
class BoxedPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   BoxedPart(BattlePanel& panel, ChangeSave change);

   Node node(const BattleProject& battle, const Document& save);

private:
   std::vector<Node> buttons(const BattleProject& battle, const std::vector<json::Object>& boxed,
                             const std::vector<std::string>& species, std::optional<int> picked);

   BattlePanel& panel_;
   ChangeSave change_;
   RowPart rows_;
   std::string species_;
   int64_t level_ = saved_creature::kNewLevel;
   int64_t steps_ = 0;
};

/// The creatures left at the nurseries, and what waits there.
class KeptPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   KeptPart(BattlePanel& panel, ChangeSave change);

   Node node(const BattleProject& battle, const Document& save);

private:
   std::vector<Node> buttons(const std::vector<std::string>& species, const std::vector<int64_t>& full,
                             std::optional<int> picked);
   Node result(const BattleProject& battle, const Document& save, const std::vector<std::string>& species) const;

   BattlePanel& panel_;
   ChangeSave change_;
   RowPart rows_;
   std::string home_;
   std::string species_;
   int64_t level_ = saved_creature::kNewLevel;
   int64_t gained_ = 0;
};

/// The section of the save the game's own code fills.
class GameBlockPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   GameBlockPart(BattlePanel& panel, ChangeSave change);

   Node node(const Document& save);

private:
   /// Takes over what the save has, when it changed.
   void take(const Document& save);

   BattlePanel& panel_;
   ChangeSave change_;
   const Document* shown_ = nullptr;
   int revision_ = -1;
   int64_t version_ = 0;
   int64_t size_ = 1;
   std::string hex_;
};

} // namespace jasper::battle_edits::views
