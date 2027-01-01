/// @file
/// See script_call_graph.h.
#include "scripts/script_call_graph.h"

#include <algorithm>
#include <deque>
#include <utility>

namespace jasper
{

ScriptCallGraph::ScriptCallGraph(const std::vector<std::string>& scripts, const Targets& calls, const Targets& jumps)
   : scripts_(scripts), calls_(calls), jumps_(jumps)
{
   for (const std::string& name : scripts_)
   {
      std::set<std::string>& next = next_[name];
      next = calls_[name];
      next.insert(jumps_[name].begin(), jumps_[name].end());
   }
}

ScriptCallGraph::Result ScriptCallGraph::check() const
{
   Result result;

   for (const std::vector<std::string>& group : groups())
   {
      std::set<std::string> members(group.begin(), group.end());

      if (group.size() > 1 || next_.at(group[0]).contains(group[0]))
      {
         if (auto found = cycle(members))
         {
            result.cycles.push_back(std::move(*found));
         }
      }

      int deepest = 1;

      // The groups this one reaches are done already.
      auto look_at = [&](const std::set<std::string>& targets, int added)
      {
         for (const std::string& target : targets)
         {
            if (auto depth = result.depths.find(target); !members.contains(target))
            {
               deepest = std::max(deepest, added + (depth != result.depths.end() ? depth->second : 0));
            }
         }
      };

      for (const std::string& name : group)
      {
         look_at(calls_.at(name), 1);
         look_at(jumps_.at(name), 0);
      }

      for (const std::string& name : group)
      {
         result.depths[name] = deepest;
      }
   }

   return result;
}

std::vector<std::vector<std::string>> ScriptCallGraph::groups() const
{
   /// A script on the way, and which of its targets comes next.
   struct Visit
   {
      std::string name;
      std::set<std::string>::const_iterator at;
      bool is_new;
   };

   std::vector<std::vector<std::string>> found;
   std::map<std::string, size_t> index;
   std::map<std::string, size_t> lowest;
   std::vector<std::string> path;
   std::set<std::string> on_path;

   for (const std::string& root : scripts_)
   {
      if (index.contains(root))
      {
         continue;
      }

      std::vector<Visit> work = {{root, next_.at(root).begin(), true}};

      while (!work.empty())
      {
         Visit& visit = work.back();
         const std::string name = visit.name;

         if (visit.is_new)
         {
            size_t number = index.size();
            index[name] = number;
            lowest[name] = number;
            path.push_back(name);
            on_path.insert(name);
            visit.is_new = false;
         }

         if (visit.at != next_.at(name).end())
         {
            const std::string& target = *visit.at++;

            if (auto targets = next_.find(target); targets != next_.end() && !index.contains(target))
            {
               work.push_back({target, targets->second.begin(), true});
            }
            else if (on_path.contains(target))
            {
               lowest[name] = std::min(lowest[name], index[target]);
            }

            continue;
         }

         work.pop_back();

         if (lowest[name] == index[name])
         {
            std::vector<std::string>& group = found.emplace_back();

            do
            {
               group.push_back(path.back());
               on_path.erase(path.back());
               path.pop_back();
            } while (group.back() != name);
         }

         if (!work.empty())
         {
            size_t& above = lowest[work.back().name];
            above = std::min(above, lowest[name]);
         }
      }
   }

   return found;
}

std::optional<std::vector<std::string>> ScriptCallGraph::cycle(const std::set<std::string>& members) const
{
   for (const std::string& name : members)
   {
      const std::set<std::string>& calls = calls_.at(name);
      auto first = std::find_if(calls.begin(), calls.end(), [&](const std::string& t) { return members.contains(t); });

      if (first == calls.end())
      {
         continue;
      }

      // Each script reached, with the one before it (none before the first).
      std::map<std::string, std::string> before = {{*first, ""}};
      std::deque<std::string> queue = {*first};

      while (!queue.empty() && !before.contains(name))
      {
         std::string current = queue.front();
         queue.pop_front();

         for (const std::string& target : next_.at(current))
         {
            if (members.contains(target) && before.try_emplace(target, current).second)
            {
               queue.push_back(target);
            }
         }
      }

      std::vector<std::string> way = {name};

      for (std::string step = before[name]; !step.empty(); step = before[step])
      {
         way.push_back(step);
      }

      way.push_back(name);
      std::reverse(way.begin(), way.end());
      return way;
   }

   return std::nullopt;
}

} // namespace jasper
