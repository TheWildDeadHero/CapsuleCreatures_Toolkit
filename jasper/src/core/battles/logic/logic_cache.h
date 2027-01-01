/// @file
/// What was read and checked of a battle's effect logic, kept until it changes.
#pragma once

#include <map>
#include <memory>
#include <optional>
#include <string>

#include "battles/logic/logic_source.h"
#include "compilers/effects/effect_error.h"

namespace jasper::battle_edits
{

/// The result of a check of all logic; see logic_check.cpp.
struct CheckedLogic;

class LogicCache
{
public:
   /// What a text was read as: a source, or what is wrong.
   struct Read
   {
      std::string file;
      std::string text;
      SharedSource source = {};
      std::optional<effects::EffectError> error = {};
   };

   std::map<const Document*, Read> sources;
   std::shared_ptr<const CheckedLogic> checked;
};

} // namespace jasper::battle_edits
