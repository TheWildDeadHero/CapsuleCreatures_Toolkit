/// @file
/// See transfer_table.h.
#include "compilers/battles/transfer_table.h"

#include <algorithm>
#include <numeric>

#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/rulesets/formula_parser.h"

namespace jasper::battles
{

namespace
{

std::vector<int> order_of(const std::vector<uint32_t>& keys)
{
   std::vector<int> places(keys.size());
   std::iota(places.begin(), places.end(), 0);
   std::ranges::stable_sort(places, {}, [&](int place) { return at(keys, place); });
   return places;
}

} // namespace

TransferTable TransferTable::compile(const RecordLayout& layout,
                                     const std::vector<std::pair<std::string, std::string>>& stats,
                                     const std::string& where)
{
   if (count_of(stats) != layout.stat_count)
   {
      refuse(where, ": ", stats.size(), " stats, the layout was compiled for ", layout.stat_count);
   }

   using Stat = std::pair<std::string, std::string>;
   std::vector<std::string> names = mapped(stats, &Stat::first);
   std::vector<std::string> transfers = mapped(stats, &Stat::second);
   layout_compiler::check_key_collisions(transfers, layout_compiler::stat_key, "stat transfer keys",
                                         where + ": stats");
   std::vector<std::string> unknown = kept(names_of(layout.transfer_defaults), [&](const std::string& name)
   {
      return !contains(names, name);
   });

   if (!unknown.empty())
   {
      refuse(where, ": monster_layout.transfer_defaults names no stat: ", join(unknown, ", "), " (stats: ",
             join(names, ", "), ")");
   }

   auto defaults_of = [&](const std::string& name)
   {
      auto stated = layout.transfer_defaults.find(name);
      return mapped(RecordLayout::per_stat_roles(), [&](const std::string& role)
      {
         bool is_stated = stated != layout.transfer_defaults.end() && stated->second.contains(role);
         return is_stated ? stated->second.at(role) : 0;
      });
   };

   return {.layout = layout, .stat_names = names, .stat_transfers = transfers,
           .stat_keys = mapped(transfers, layout_compiler::stat_key),
           .custom_keys = mapped(layout.custom, &CustomRole::transfer_key),
           .stat_defaults = mapped(names, defaults_of)};
}

void TransferTable::mark_egg_role(const std::string& role)
{
   custom_keys = mapped(layout.custom, [&](const CustomRole& one)
   {
      return one.name == role ? layout_compiler::role_key(kEggRole) : one.transfer_key();
   });
}

std::vector<int> TransferTable::stat_order() const
{
   return order_of(stat_keys);
}

std::vector<int> TransferTable::custom_order() const
{
   return order_of(custom_keys);
}

uint32_t TransferTable::hash() const
{
   std::vector<uint32_t> values = {layout.hash};
   append(values, stat_keys);
   return layout_compiler::hash_of(values);
}

} // namespace jasper::battles
