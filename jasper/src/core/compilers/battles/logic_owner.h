/// @file
/// Something of a battle that has logic: a move, a passive, a condition.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/checks.h"

namespace jasper::battles
{

struct LogicOwner
{
   Codes name = {};                      ///< Its name in the game.
   std::string source_name = {};         ///< Its name in the file.
   std::vector<std::string> tags = {};   ///< Words other logic finds it by.

   /// @name Its point handlers in the battle's table, and its place among the owners of logic
   ///@{
   int first_handler = 0;
   int handler_count = 0;
   int point_mask = 0;
   int owner = 0;
   ///@}
};

/// An entry of a table of handlers.
struct HandlerRef
{
   int hook;    ///< The hook or point.
   int count;
   int first;
};

} // namespace jasper::battles
