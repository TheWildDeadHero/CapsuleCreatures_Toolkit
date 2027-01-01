/// @file
/// See scenario_words.h.
#include "battles/bench/scenario_words.h"

#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::scenario_words
{

const std::vector<std::string>& traces()
{
   static const std::vector<std::string> kTraces = {kGenerator, "vm", kEvents};
   return kTraces;
}

const std::vector<std::string>& controllers()
{
   static const std::vector<std::string> kControllers = {kDefaultController, kPlayerController};
   return kControllers;
}

const std::vector<std::string>& party_flags()
{
   static const std::vector<std::string> kFlags = {kNoEscape, kUnowned};
   return kFlags;
}

const std::vector<std::string>& answer_kinds()
{
   static const std::vector<std::string> kKinds = {"choice", "learn_move", "switch_target"};
   return kKinds;
}

const std::vector<std::string>& stop_kinds()
{
   static const std::vector<std::string> kKinds = {kStopEnd, "turns", "steps"};
   return kKinds;
}

std::vector<std::string> traces_of(const json::Object& scenario)
{
   const json::Object* given = scenario.child(kTrace);
   return kept(traces(), [&](const std::string& one)
   {
      return given != nullptr && given->get(one) == json::Value(true);
   });
}

std::string generator_of(const json::Object& scenario)
{
   const json::Value& name = scenario.get(kGenerator);
   return battles::is_identifier(name) ? *name.text() : kDefaultGenerator;
}

json::Value number(const std::string& text)
{
   constexpr int kDecimal = 10;
   std::optional<int64_t> found = whole_number(text, kDecimal);
   return found ? json::Value(*found) : json::Value();
}

} // namespace jasper::battle_edits::scenario_words
