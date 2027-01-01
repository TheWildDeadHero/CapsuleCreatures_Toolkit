/// @file
/// See field_profile_check.h.
#include "compilers/field_profile_check.h"

#include <algorithm>
#include <map>
#include <set>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::field_profile_check
{

namespace
{

constexpr const char* kSchema = "capsule.field/1";

/// The stage that only runs where a script has ended, and the condition that says so.
constexpr std::string_view kRelease = "release";
constexpr const char* kReleaseNeeds = "script_running";

constexpr const char* kEvent = "event";

const std::vector<std::string> kFileKeys = {"schema", "frame", "parts", "fade", "warp", "step_events", "scripts",
                                            "intent", "field_cells", "editor"};
const std::vector<std::string> kWarpKeys = {"door_enter", "leave", "covered_until", "load_frames", "on_load_frame",
                                            "arrive_with", "arrive", "fade_in", "exit_door", "exit_hook", "field_runs",
                                            "starting"};
const std::vector<std::string> kScriptKeys = {"end", "release", "spotters_stop", "start", "stop"};

/// Conditions that hold where an item is.
using Holding = std::set<std::string>;

/// The kinds of hooks that are called with values of their own.
enum class HookKind
{
   StepScript,
   Check,
   Event,
   ScriptStart,
   ScriptEnd,
   Intent,
   CellMetatile,
   CellMovement,
   WarpStart,
};

/// The keys of an object that are not among the known ones, as a message shows them; empty when all are known.
std::string unknown_keys(const json::Object& object, const std::vector<std::string>& known)
{
   std::vector<std::string> unknown;

   for (const std::string& key : object.keys())
   {
      if (!contains(known, key))
      {
         unknown.push_back(key);
      }
   }

   std::ranges::sort(unknown);
   return unknown.empty() ? "" : json::repr(json::Array::of(unknown));
}

bool has_exactly(const json::Object& object, const std::vector<std::string>& keys)
{
   return object.size() == keys.size() && unknown_keys(object, keys).empty();
}

int64_t number(const json::Value& value, int64_t least, int64_t most, const std::string& where)
{
   if (value.integer() == nullptr || *value.integer() < least || *value.integer() > most)
   {
      throw ManifestError(message(where, ": a whole number from ", least, " to ", most));
   }

   return *value.integer();
}

void check_flag(const json::Value& value, const std::string& where)
{
   if (value.flag() == nullptr)
   {
      throw ManifestError(where + ": true or false");
   }
}

/// Goes through a profile and remembers how each hook is used.
class Checker
{
public:
   void check(const json::Object& profile)
   {
      const std::string where = "profile";

      if (std::string unknown = unknown_keys(profile, kFileKeys); !unknown.empty())
      {
         throw ManifestError(message(where, ": unknown keys ", unknown));
      }

      if (!profile.get("schema").is(kSchema))
      {
         throw ManifestError(message(where, ": schema is not ", kSchema));
      }

      if (!profile.contains("frame"))
      {
         throw ManifestError(where + ": no \"frame\"");
      }

      check_parts(profile.get("parts", json::Object()), where + ": parts");
      check_items(profile.get("frame"), where + ": frame", {}, false);

      if (profile.contains("fade"))
      {
         check_fade(profile.get("fade"), where + ": fade");
      }

      json::Object standard = {{"order", json::Array::of(standard_steps())}};
      check_warp(profile.get("warp", json::Object()), where + ": warp");
      check_steps(profile.get("step_events", standard), where + ": step_events");
      check_scripts(profile.get("scripts", json::Object()), where + ": scripts");
      check_cells(profile.get("field_cells", json::Object()), where + ": field_cells");

      if (profile.contains("intent"))
      {
         typed_hook(profile.get("intent"), HookKind::Intent, kIntent, where + ": intent");
      }
   }

private:
   // -- hooks ---------------------------------------------------------------------------------------------------------

   static std::string name_after(std::string_view text, std::string_view prefix, const std::string& where)
   {
      std::string name(text.substr(prefix.size()));

      if (!is_name(name))
      {
         throw ManifestError(message(where, ": hook name ", json::repr(name), " is not a lower-case identifier"));
      }

      return name;
   }

   void note(const std::string& name, bool is_condition, const std::string& where)
   {
      if (typed_.contains(name))
      {
         throw ManifestError(message(where, ": hook ", json::repr(name), " is already used as another kind of hook"));
      }

      if (hooks_.try_emplace(name, is_condition).first->second != is_condition)
      {
         throw ManifestError(message(where, ": hook ", json::repr(name),
                                     " is used both as a hook and as a condition"));
      }
   }

   static std::string_view text_after(const json::Value& value, std::string_view prefix, const std::string& where)
   {
      if (value.text() == nullptr || !value.text()->starts_with(prefix))
      {
         throw ManifestError(message(where, ": \"", prefix, "NAME\""));
      }

      return *value.text();
   }

   void plain_hook(const json::Value& value, bool is_condition, const std::string& where)
   {
      std::string_view prefix = is_condition ? kHookIf : kHook;
      note(name_after(text_after(value, prefix, where), prefix, where), is_condition, where);
   }

   void typed_hook(const json::Value& value, HookKind kind, std::string_view prefix, const std::string& where)
   {
      std::string name = name_after(text_after(value, prefix, where), prefix, where);

      if (hooks_.contains(name) || typed_.try_emplace(name, kind).first->second != kind)
      {
         throw ManifestError(message(where, ": hook ", json::repr(name), " is already used as another kind of hook"));
      }
   }

   // -- the frame -----------------------------------------------------------------------------------------------------

   /// Checks a condition.
   /// @return it without its negation
   std::string check_condition(const json::Value& value, const std::string& where)
   {
      if (value.text() == nullptr)
      {
         throw ManifestError(where + ": a condition is a string");
      }

      std::string bare = value.text()->substr(value.text()->starts_with(kNot) ? kNot.size() : 0);

      if (bare.starts_with(kHookIf))
      {
         note(name_after(bare, kHookIf, where), true, where);
      }
      else if (!contains(conditions(), bare))
      {
         throw ManifestError(message(where, ": unknown condition ", json::repr(bare), " (one of ",
                                     join(conditions(), ", "), ", or ", kHookIf, "NAME)"));
      }

      return bare;
   }

   void check_items(const json::Value& value, const std::string& where, const Holding& holding, bool is_in_part)
   {
      if (value.array() == nullptr)
      {
         throw ManifestError(where + ": a list of items");
      }

      const json::Array& items = *value.array();

      for (size_t i = 0; i < items.size(); i++)
      {
         std::string here = message(where, "[", i, "]");
         const json::Object* choice = items[i].object();

         if (const std::string* item = items[i].text())
         {
            check_item(*item, here, i + 1 == items.size(), holding, is_in_part);
         }
         else if (choice != nullptr && has_exactly(*choice, {"first"}))
         {
            check_choice(choice->get("first"), here + ".first", holding, is_in_part);
         }
         else
         {
            throw ManifestError(here + ": a stage, \"hook:NAME\", \"part:NAME\", \"end\" or {\"first\": [...]}");
         }
      }
   }

   void check_item(const std::string& item, const std::string& where, bool is_last, const Holding& holding,
                   bool is_in_part)
   {
      if (item == kEnd)
      {
         if (is_in_part)
         {
            throw ManifestError(where + ": a part does not end the frame");
         }

         if (!is_last)
         {
            throw ManifestError(where + ": \"end\" is the last item of its list");
         }
      }
      else if (item.starts_with(kHook))
      {
         note(name_after(item, kHook, where), false, where);
      }
      else if (item.starts_with(kPart))
      {
         std::string name = name_after(item, kPart, where);

         if (is_in_part)
         {
            throw ManifestError(where + ": a part runs no part");
         }

         if (!parts_.contains(name))
         {
            throw ManifestError(message(where, ": no part ", json::repr(name), " in \"parts\""));
         }
      }
      else if (!contains(stages(), item))
      {
         throw ManifestError(message(where, ": unknown stage ", json::repr(item)));
      }
      else if (item == kRelease && !holding.contains(kReleaseNeeds))
      {
         throw ManifestError(message(where, ": \"", kRelease, "\" runs only inside a branch when \"", kReleaseNeeds,
                                     "\""));
      }
   }

   void check_choice(const json::Value& value, const std::string& where, const Holding& holding, bool is_in_part)
   {
      if (value.array() == nullptr || value.array()->empty())
      {
         throw ManifestError(where + ": a non-empty list of branches");
      }

      const json::Array& branches = *value.array();

      for (size_t i = 0; i < branches.size(); i++)
      {
         std::string here = message(where, "[", i, "]");
         const json::Object* branch = branches[i].object();

         if (branch != nullptr && has_exactly(*branch, {"else"}))
         {
            if (i + 1 != branches.size())
            {
               throw ManifestError(here + ": \"else\" is the last branch");
            }

            check_items(branch->get("else"), here + ".else", holding, is_in_part);
         }
         else if (branch != nullptr && has_exactly(*branch, {"when", "do"}))
         {
            std::string condition = check_condition(branch->get("when"), here + ".when");
            Holding inside = holding;

            if (!branch->text("when")->starts_with(kNot))
            {
               inside.insert(condition);
            }

            check_items(branch->get("do"), here + ".do", inside, is_in_part);
         }
         else
         {
            throw ManifestError(here + ": {\"when\": ..., \"do\": [...]} or, last, {\"else\": [...]}");
         }
      }
   }

   void check_parts(const json::Value& value, const std::string& where)
   {
      if (value.object() == nullptr)
      {
         throw ManifestError(where + ": an object of named lists of items");
      }

      for (const auto& [name, items] : *value.object())
      {
         std::string here = message(where, ".", name);

         if (!is_name(name))
         {
            throw ManifestError(message(here, ": part name ", json::repr(name), " is not a lower-case identifier"));
         }

         check_items(items, here, {}, true);
         parts_.insert(name);
      }
   }

   // -- the other sections --------------------------------------------------------------------------------------------

   static void check_fade(const json::Value& value, const std::string& where)
   {
      const json::Object* fade = value.object();
      std::string style = fade != nullptr ? fade->text_or("style", "") : "";

      if (style != kLinear && style != kStepped)
      {
         throw ManifestError(message(where, ": an object whose style is one of ", kLinear, ", ", kStepped));
      }

      bool is_linear = style == kLinear;
      std::vector<std::string> known = {"style", "delta", "alternate", "hold", "from_shown", "first_at_once"};

      if (is_linear)
      {
         known = {"style", "frames"};
      }

      if (std::string unknown = unknown_keys(*fade, known); !unknown.empty())
      {
         throw ManifestError(message(where, ": unknown keys ", unknown, " for a ", style, " fade"));
      }

      if (is_linear)
      {
         number(fade->get("frames", 0), 0, kMostFrames, where + ".frames");
         return;
      }

      if (!fade->contains("delta"))
      {
         throw ManifestError(where + ": a stepped fade needs \"delta\"");
      }

      number(fade->get("delta"), 1, kFullFade, where + ".delta");
      number(fade->get("hold", 0), 0, kMostFrames, where + ".hold");

      for (const char* key : {"alternate", "from_shown", "first_at_once"})
      {
         check_flag(fade->get(key, false), message(where, ".", key));
      }
   }

   void check_warp(const json::Value& value, const std::string& where)
   {
      if (value.object() == nullptr)
      {
         throw ManifestError(where + ": an object");
      }

      const json::Object& warp = *value.object();

      if (std::string unknown = unknown_keys(warp, kWarpKeys); !unknown.empty())
      {
         throw ManifestError(message(where, ": unknown keys ", unknown));
      }

      for (const WarpChoice& choice : kWarpChoices)
      {
         json::Value chosen = warp.get(choice.key, choice.standard);

         if (!chosen.is(choice.standard) && !chosen.is(choice.other))
         {
            throw ManifestError(message(where, ".", choice.key, ": \"", choice.standard, "\" or \"", choice.other,
                                        "\""));
         }
      }

      check_hook_list(warp, "leave", false, where);
      check_hook_list(warp, "covered_until", true, where);
      check_hook_list(warp, "arrive", false, where);
      check_covered_frames(warp, where);

      if (json::Value loader = warp.get("arrive_with", "engine"); !loader.is("engine"))
      {
         plain_hook(loader, false, where + ".arrive_with");
      }

      if (const json::Value& fade_in = warp.get("fade_in"); !fade_in.is_null())
      {
         if (fade_in.object() == nullptr || !has_exactly(*fade_in.object(), {"when", "step"}))
         {
            throw ManifestError(where + ".fade_in: {\"when\": \"hook_if:NAME\", \"step\": N}");
         }

         plain_hook(fade_in.object()->get("when"), true, where + ".fade_in.when");
         number(fade_in.object()->get("step"), 1, kFullFade, where + ".fade_in.step");
      }

      if (const json::Value& exit = warp.get("exit_hook"); !exit.is_null())
      {
         plain_hook(exit, true, where + ".exit_hook");
      }

      check_flag(warp.get("field_runs", false), where + ".field_runs");

      if (const json::Value& starting = warp.get("starting"); !starting.is_null())
      {
         typed_hook(starting, HookKind::WarpStart, kWarpStart, where + ".starting");
      }
   }

   void check_hook_list(const json::Object& warp, const std::string& key, bool are_conditions, const std::string& where)
   {
      json::Value hooks = warp.get(key, json::Array());

      if (hooks.array() == nullptr)
      {
         throw ManifestError(message(where, ".", key, ": a list"));
      }

      for (size_t i = 0; i < hooks.array()->size(); i++)
      {
         plain_hook((*hooks.array())[i], are_conditions, message(where, ".", key, "[", i, "]"));
      }
   }

   void check_covered_frames(const json::Object& warp, const std::string& where)
   {
      constexpr int kDecimal = 10;

      int64_t count = number(warp.get("load_frames", 0), 0, kMostFrames, where + ".load_frames");
      json::Value hooks = warp.get("on_load_frame", json::Object());

      if (hooks.object() == nullptr)
      {
         throw ManifestError(where + ".on_load_frame: an object of frame numbers");
      }

      for (const auto& [key, hook] : *hooks.object())
      {
         std::string here = message(where, ".on_load_frame[", key, "]");
         bool has_digits = !key.empty() && key.find_first_not_of("0123456789") == std::string::npos;
         std::optional<int64_t> frame = has_digits ? whole_number(key, kDecimal) : std::nullopt;

         if (!frame || *frame < 1 || *frame > count)
         {
            throw ManifestError(message(here, ": a covered frame, 1 to load_frames (", count, ")"));
         }

         plain_hook(hook, false, here);
      }
   }

   void check_steps(const json::Value& value, const std::string& where)
   {
      static const std::map<std::string, HookKind> kKinds = {
         {"on_step", HookKind::StepScript}, {"check", HookKind::Check}, {kEvent, HookKind::Event},
      };

      const json::Object* steps = value.object();

      if (steps == nullptr || !unknown_keys(*steps, {"order", "no_step_on"}).empty() || !steps->contains("order"))
      {
         throw ManifestError(where + ": {\"order\": [...], \"no_step_on\": [...]}");
      }

      const json::Array* order = steps->array("order");

      if (order == nullptr || order->empty())
      {
         throw ManifestError(where + ".order: a non-empty list");
      }

      std::map<std::string, int> counts;

      for (size_t i = 0; i < order->size(); i++)
      {
         std::string here = message(where, ".order[", i, "]");
         const std::string* plain = (*order)[i].text();
         const json::Object* object = (*order)[i].object();
         const auto* hooked = object != nullptr && object->size() == 1 ? &*object->begin() : nullptr;
         auto known = std::ranges::find_if(hooked_steps(), [&](const HookedStep& step)
         {
            return hooked != nullptr && step.item == hooked->first;
         });

         if (plain != nullptr && contains(plain_steps(), *plain))
         {
            counts[*plain]++;
         }
         else if (known != hooked_steps().end())
         {
            typed_hook(hooked->second, kKinds.at(known->item), known->prefix, here);
            counts[known->item]++;
         }
         else
         {
            throw ManifestError(message(here, ": one of ", join(plain_steps(), ", "),
                                        ", or {\"on_step\" | \"check\" | \"event\": HOOK}"));
         }
      }

      for (const auto& [item, count] : counts)
      {
         if (count > 1 && contains(plain_steps(), item))
         {
            throw ManifestError(message(where, ".order: ", json::repr(item), " more than once"));
         }
      }

      if (counts[kEvent] != 1)
      {
         throw ManifestError(where + ".order: \"event\" exactly once (the field's event is taken there)");
      }

      json::Value kinds = steps->get("no_step_on", json::Array());
      bool are_kinds = kinds.array() != nullptr && std::ranges::all_of(*kinds.array(), [](const json::Value& kind)
      {
         return kind.text() != nullptr && contains(behavior_kinds(), *kind.text());
      });

      if (!are_kinds)
      {
         throw ManifestError(message(where, ".no_step_on: a list of ", join(behavior_kinds(), ", ")));
      }
   }

   void check_scripts(const json::Value& value, const std::string& where)
   {
      if (value.object() == nullptr || !unknown_keys(*value.object(), kScriptKeys).empty())
      {
         throw ManifestError(message(where, ": an object of ", join(kScriptKeys, ", ")));
      }

      const json::Object& scripts = *value.object();

      if (scripts.contains("start"))
      {
         typed_hook(scripts.get("start"), HookKind::ScriptStart, kScriptStart, where + ".start");
      }

      if (scripts.contains("end"))
      {
         typed_hook(scripts.get("end"), HookKind::ScriptEnd, kHook, where + ".end");
      }

      if (scripts.contains("stop"))
      {
         plain_hook(scripts.get("stop"), true, where + ".stop");
      }

      if (scripts.contains(kRelease))
      {
         plain_hook(scripts.get(kRelease), false, message(where, ".", kRelease));
      }

      check_flag(scripts.get("spotters_stop", false), where + ".spotters_stop");
   }

   void check_cells(const json::Value& value, const std::string& where)
   {
      constexpr std::array<HookKind, kCellHooks.size()> kKinds = {HookKind::CellMetatile, HookKind::CellMovement};
      std::vector<std::string> keys;
      std::ranges::transform(kCellHooks, std::back_inserter(keys), &CellHook::key);

      if (value.object() == nullptr || !unknown_keys(*value.object(), keys).empty())
      {
         throw ManifestError(message(where, ": an object of ", join(keys, ", ")));
      }

      for (size_t i = 0; i < kCellHooks.size(); i++)
      {
         const CellHook& hook = kCellHooks[i];

         if (value.object()->contains(hook.key))
         {
            typed_hook(value.object()->get(hook.key), kKinds[i], hook.prefix, message(where, ".", hook.key));
         }
      }
   }

   std::set<std::string> parts_;

   /// Plain hooks, and whether each is asked as a condition.
   std::map<std::string, bool> hooks_;
   std::map<std::string, HookKind> typed_;
};

} // namespace

const std::vector<std::string>& stages()
{
   static const std::vector<std::string> kStages = {
      "banner", "darkness", "fade", "field", "field_effects", "field_held", "map", "parallel", "release", "screen",
      "script", "script_frame", "sprites", "take_event", "text_layer", "timer", "timer_draw", "transition",
   };
   return kStages;
}

const std::vector<std::string>& conditions()
{
   static const std::vector<std::string> kConditions = {"field_locked", "previewing", kReleaseNeeds, "transitioning"};
   return kConditions;
}

const std::vector<std::string>& plain_steps()
{
   static const std::vector<std::string> kSteps = {"spotter", "on_frame", kEvent, "expiry", "trigger", "frame_trigger"};
   return kSteps;
}

const std::vector<HookedStep>& hooked_steps()
{
   static const std::vector<HookedStep> kSteps = {
      {"on_step", "hook_script:"}, {"check", std::string(kHook)}, {kEvent, "hook_event:"},
   };
   return kSteps;
}

const std::vector<std::string>& standard_steps()
{
   static const std::vector<std::string> kSteps = {kEvent, "expiry", "trigger"};
   return kSteps;
}

const std::vector<std::string>& behavior_kinds()
{
   static const std::vector<std::string> kKinds = {"slide", "ledge", "push", "counter"};
   return kKinds;
}

bool is_name(std::string_view text)
{
   constexpr std::string_view kDigits = "0123456789";
   constexpr std::string_view kParts = "abcdefghijklmnopqrstuvwxyz_0123456789";

   return !text.empty() && kDigits.find(text.front()) == std::string_view::npos &&
          text.find_first_not_of(kParts) == std::string_view::npos;
}

std::optional<std::string> problem(const json::Object& profile)
{
   try
   {
      Checker().check(profile);
      return std::nullopt;
   }
   catch (const ManifestError& e)
   {
      return e.what();
   }
}

} // namespace jasper::field_profile_check
