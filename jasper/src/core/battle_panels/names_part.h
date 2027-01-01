/// @file
/// A short list of names chosen from others, such as the passives of a species.
#pragma once

#include <functional>
#include <limits>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"

namespace jasper::battle_edits::views
{

class NamesPart
{
public:
   struct Looks
   {
      std::function<std::string(const std::string&)> line = {};   ///< What the list shows of a name.
      int most = std::numeric_limits<int>::max();                 ///< Most names.
      bool is_ordered = true;                                     ///< Whether their order matters.
   };

   /// @param panel  the panel it is in, which must outlive it
   /// @param noun   one of the names, as people say it
   NamesPart(BattlePanel& panel, std::string noun);

   /// @param title   shown above the list (empty: none)
   /// @param offers  the names that can be added
   /// @param set     takes the changed list
   Node node(const std::string& title, const std::vector<std::string>& names, const std::vector<std::string>& offers,
             const std::function<void(const std::vector<std::string>&)>& set, const Looks& looks);

   /// The same as it usually looks.
   Node node(const std::string& title, const std::vector<std::string>& names, const std::vector<std::string>& offers,
             const std::function<void(const std::vector<std::string>&)>& set);

private:
   BattlePanel& panel_;
   std::string noun_;
   std::string picked_;
};

} // namespace jasper::battle_edits::views
