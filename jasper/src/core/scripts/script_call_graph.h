/// @file
/// Who calls whom among a game's scripts. A call adds to the depth of the machine's stack; a jump does not.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

namespace jasper
{

class ScriptCallGraph
{
public:
   using Targets = std::map<std::string, std::set<std::string>>;

   /// @param scripts  in the order of their declaration
   ScriptCallGraph(const std::vector<std::string>& scripts, const Targets& calls, const Targets& jumps);

   struct Result
   {
      std::map<std::string, int> depths;              ///< How deep each script calls.
      std::vector<std::vector<std::string>> cycles;   ///< The scripts that call themselves, with the way back.
   };

   Result check() const;

private:
   /// The scripts that reach each other, a group after the groups it reaches (Tarjan's algorithm, without recursion: a
   /// long chain of scripts would exhaust the stack).
   std::vector<std::vector<std::string>> groups() const;

   /// A call inside a group and the shortest way back to where it started, or nothing when the group only jumps.
   std::optional<std::vector<std::string>> cycle(const std::set<std::string>& members) const;

   std::vector<std::string> scripts_;
   Targets calls_;
   Targets jumps_;
   Targets next_;   ///< Both together.
};

} // namespace jasper
