/// @file
/// See plan_exit.h.
#include "assets/screens/plans/plan_exit.h"

#include <algorithm>

#include "assets/screens/plans/plan_fields.h"
#include "assets/screens/plans/plan_words.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

bool PlanExit::is_replacing() const
{
   return call.starts_with("replace");
}

bool PlanExit::is_unfaded() const
{
   return call.ends_with("_now");
}

std::vector<std::pair<int, std::string>> PlanExit::frames(int fade_calls) const
{
   std::string then =
      is_replacing()
         ? message(next.empty() ? "the next screen" : next,
                   "'s setup makes its first call (what is below stays given up)")
         : "what is below resumes (a screen's setup again with resumed = true, or the field's Host::resume steps)";

   if (is_unfaded())
   {
      return {{0, call + "(): no out fade; the frame's other steps run, the screen leaves at its end"}, {1, then}};
   }

   std::string first = fade_calls > 0
                          ? message("(): the out fade's first call (", fade_calls, " calls, one a frame)")
                          : std::string("(): no out fade (out is none)");
   std::vector<std::pair<int, std::string>> made = {{0, call + first}};

   if (fade_calls > 1)
   {
      made.emplace_back(fade_calls - 1, "the out fade's last call");
   }

   int leaves = std::max(1, fade_calls);
   made.emplace_back(leaves, "the screen leaves (Screen::leave(false)); nothing else runs");
   made.emplace_back(leaves + 1, then);
   return made;
}

void PlanExit::check(const json::Value& value, const PlanWords& words)
{
   static const std::vector<std::string> kKeys = {"call", "next"};
   const json::Object* given = value.object();

   if (given == nullptr ||
       std::ranges::any_of(given->keys(), [](const std::string& key) { return !contains(kKeys, key); }))
   {
      throw DocumentError(message("an exit is {", join(kKeys, ", "), "}"));
   }

   json::Value call = given->get("call", kClose);
   const std::string* name = call.text();

   if (name == nullptr || std::ranges::find(kCalls, *name) == kCalls.end())
   {
      throw DocumentError(
         message("exit call ", json::repr(call), ": one of ", join({kCalls.begin(), kCalls.end()}, ", ")));
   }

   if (!contains(words.exits, *name))
   {
      throw DocumentError(message("the engine's screen.h has no ", *name, "() (it came with a newer engine)"));
   }

   const json::Value& next = given->get("next");

   if (!next.is_null() && !next.is("") && !plan_fields::is_name(next))
   {
      throw DocumentError(message("exit next ", json::repr(next), ": a plan's snake_case name"));
   }
}

} // namespace jasper
