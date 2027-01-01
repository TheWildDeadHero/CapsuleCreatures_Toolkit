/// @file
/// Carries a creature's record over to a game with another layout, as the engine does it.
#pragma once

#include <set>
#include <string>
#include <vector>

#include "battles/previews/record_codec.h"

namespace jasper::battle_edits
{

/// A record that came from another game.
struct ImportedRecord
{
   json::Object record;
   std::set<std::string> received;     ///< The roles that came over whole.
   bool is_narrowed;                   ///< Whether a value was too large here.
   bool is_dropped;                    ///< Whether something has no place here.
   bool is_defaulted;                  ///< Whether something did not come.
   bool is_egg;                        ///< Whether it is an egg, which this layout can't mark.

   std::vector<std::string> flags() const;
};

namespace record_exchange
{

/// The bytes a game sends for a record.
record_codec::Bytes send(const battles::TransferTable& table, const json::Object& values);

/// Reads a record another game sent; throws DocumentError.
ImportedRecord receive(const battles::TransferTable& table, const record_codec::Bytes& data);

} // namespace record_exchange

} // namespace jasper::battle_edits
