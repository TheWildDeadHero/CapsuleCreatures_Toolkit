/// @file
/// How a creature's record is carried over to another game: the keys of its stats and custom roles.
#pragma once

#include <cstdint>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/record_layout.h"

namespace jasper::battles
{

struct TransferTable
{
   /// The name that gives the role that marks an egg its key, in every game.
   static constexpr const char* kEggRole = "egg";

   RecordLayout layout;
   std::vector<std::string> stat_names;
   std::vector<std::string> stat_transfers;        ///< The stats' keys as the structure states them.
   std::vector<uint32_t> stat_keys;                ///< The same as numbers.
   std::vector<uint32_t> custom_keys;              ///< The custom roles' keys.
   std::vector<std::vector<int>> stat_defaults;    ///< What each stat the other game lacks gets, role by role.

   /// Makes a layout's table; throws ManifestError.
   /// @param stats  the stats' names and keys
   static TransferTable compile(const RecordLayout& layout,
                                const std::vector<std::pair<std::string, std::string>>& stats,
                                const std::string& where);

   /// Gives the role that marks an egg the key all games share.
   void mark_egg_role(const std::string& role);

   /// @name The stats' and the custom roles' places in the order of their keys
   ///@{
   std::vector<int> stat_order() const;
   std::vector<int> custom_order() const;
   ///@}

   /// A hash of the layout and the stats' keys.
   uint32_t hash() const;
};

} // namespace jasper::battles
