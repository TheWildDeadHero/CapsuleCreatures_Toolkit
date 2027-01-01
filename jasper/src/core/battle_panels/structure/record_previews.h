/// @file
/// The parts below the record's table: what transfers give, and previews of reading and sending a record.
#pragma once

#include <string>

#include "battle_panels/battle_panel.h"
#include "battle_panels/structure/record_values.h"
#include "battles/battle_project.h"

namespace jasper::battle_edits::views
{

/// What a stat gets that the sending game doesn't have.
Node transfer_defaults_node(BattlePanel& panel, const BattleProject& battle);

/// What the engine reads from a record, and writes into its derived roles.
class DerivedPart
{
public:
   explicit DerivedPart(BattlePanel& panel);

   Node node(const BattleProject& battle);

private:
   RecordValues values_;
};

/// A record sent from one game to another.
class TransferPart
{
public:
   explicit TransferPart(BattlePanel& panel);

   Node node(const BattleProject& battle);

private:
   Node result(const BattleProject& battle) const;
   void set_sender(const std::string& path);

   BattlePanel& panel_;
   RecordValues values_;
   std::string sender_;      ///< The other game's battle file, or nothing for this game.
   bool is_run_ = false;     ///< Whether the record was sent once.
};

} // namespace jasper::battle_edits::views
