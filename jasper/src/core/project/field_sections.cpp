/// @file
/// See field_sections.h.
#include "project/field_sections.h"

#include <algorithm>

#include "compilers/field_profile_check.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::field_sections
{

namespace
{

namespace words = field_profile_check;

/// @name Keys of a profile
///@{
constexpr const char* kFade = "fade";
constexpr const char* kStyle = "style";
constexpr const char* kWarp = "warp";
constexpr const char* kLoadFrames = "load_frames";
constexpr const char* kOnLoadFrame = "on_load_frame";
constexpr const char* kFadeIn = "fade_in";
constexpr const char* kWhen = "when";
constexpr const char* kStep = "step";
constexpr const char* kFieldRuns = "field_runs";
constexpr const char* kStarting = "starting";
constexpr const char* kSteps = "step_events";
constexpr const char* kOrder = "order";
constexpr const char* kNoStep = "no_step_on";
constexpr const char* kEvent = "event";
constexpr const char* kScripts = "scripts";
constexpr const char* kCells = "field_cells";
constexpr const char* kSpottersStop = "spotters_stop";
constexpr const char* kIntent = "intent";
///@}

/// The step a new stepped fade starts with: eight steps for a fade.
constexpr int64_t kNewDelta = 2;

const json::Object& section(const json::Object& profile, std::string_view key)
{
   static const json::Object kNone;
   const json::Object* found = profile.child(key);
   return found != nullptr ? *found : kNone;
}

/// Changes a section, which is left out of the file when it is empty then.
template <typename Change>
void change_section(json::Object& profile, const std::string& key, const Change& change)
{
   json::Object& section = profile.child_or_new(key);
   change(section);

   if (section.empty())
   {
      profile.remove(key);
   }
}

/// Sets a value, or removes the key for the one that needs no telling.
void set_or_remove(json::Object& object, const std::string& key, const json::Value& value, bool is_standard)
{
   if (is_standard)
   {
      object.remove(key);
   }
   else
   {
      object.set(key, value);
   }
}

/// A hook as the file names it.
std::string written(const std::string& name, std::string_view prefix)
{
   std::string bare = trimmed(name);

   if (bare.empty() || bare.find_first_of(": \t\r\n\f\v") != std::string::npos)
   {
      throw DocumentError(message(json::repr(name), ": a hook is named by a plain function name"));
   }

   return std::string(prefix) + bare;
}

void set_hook(json::Object& object, const std::string& key, const Hook& name, std::string_view prefix)
{
   bool is_none = !name || name->empty();
   set_or_remove(object, key, is_none ? json::Value() : json::Value(written(*name, prefix)), is_none);
}

Hook hook_in(const json::Object& object, const std::string& key)
{
   const json::Value* text = object.find(key);
   return text != nullptr && text->text() != nullptr ? Hook(hook_name(*text)) : std::nullopt;
}

const HookList& hook_list(const std::string& key)
{
   auto found = std::ranges::find_if(kHookLists, [&](const HookList& list) { return key == list.key; });

   if (found == kHookLists.end())
   {
      throw DocumentError(message("the warp has no hook list ", json::repr(key)));
   }

   return *found;
}

/// Checks that a fade has a value: "frames" belongs to a linear one, everything else to a stepped one.
void check_fade_key(const json::Object& profile, const std::string& key)
{
   std::string style = fade_style(profile);

   if (style.empty())
   {
      throw DocumentError("choose the fade's style first");
   }

   if ((key == kFrames) != (style == words::kLinear))
   {
      throw DocumentError(message("a ", style, " fade has no ", json::repr(key)));
   }
}

/// Writes the step events; the engine's own order without kinds is left out.
void write_steps(json::Object& profile, const std::vector<Step>& steps, const std::vector<std::string>& kinds)
{
   json::Array order;

   for (const Step& step : steps)
   {
      auto hooked = std::ranges::find(words::hooked_steps(), step.item, &words::HookedStep::item);

      if (!step.hook && contains(words::plain_steps(), step.item))
      {
         order.add(step.item);
      }
      else if (step.hook && hooked != words::hooked_steps().end())
      {
         order.add(json::Object{{step.item, written(*step.hook, hooked->prefix)}});
      }
      else
      {
         throw DocumentError(message(json::repr(step.item), ": one of ", join(words::plain_steps(), ", "),
                                     ", or on_step, check, event with a hook"));
      }
   }

   if (kinds.empty() && order == json::Array::of(words::standard_steps()))
   {
      profile.remove(kSteps);
      return;
   }

   json::Object section = {{kOrder, order}};
   std::vector<std::string> sorted;

   for (const std::string& kind : words::behavior_kinds())
   {
      if (contains(kinds, kind))
      {
         sorted.push_back(kind);
      }
   }

   if (!sorted.empty())
   {
      section.set(kNoStep, json::Array::of(sorted));
   }

   profile.set(kSteps, section);
}

} // namespace

std::string hook_name(const json::Value& text)
{
   std::string name = text.text() != nullptr ? *text.text() : "";
   size_t colon = name.find(':');
   return colon != std::string::npos ? name.substr(colon + 1) : name;
}

// -- the fade ---------------------------------------------------------------------------------------------------------

std::string fade_style(const json::Object& profile)
{
   return section(profile, kFade).text_or(kStyle, "");
}

void set_fade_style(json::Object& profile, const std::string& style)
{
   if (style == fade_style(profile))
   {
      return;
   }

   json::Object fade = {{kStyle, style}};

   if (style == words::kStepped)
   {
      fade.set(kDelta, kNewDelta);
   }

   set_or_remove(profile, kFade, fade, style.empty());
}

int64_t fade_number(const json::Object& profile, const std::string& key)
{
   return section(profile, kFade).integer(key, key == kDelta ? 1 : 0);
}

void set_fade_number(json::Object& profile, const std::string& key, int64_t number)
{
   check_fade_key(profile, key);

   // A stepped fade always tells its step.
   set_or_remove(profile.child_or_new(kFade), key, number, number == 0 && key != kDelta);
}

bool fade_flag(const json::Object& profile, const std::string& key)
{
   return section(profile, kFade).get(key).is_truthy();
}

void set_fade_flag(json::Object& profile, const std::string& key, bool is_on)
{
   check_fade_key(profile, key);
   set_or_remove(profile.child_or_new(kFade), key, is_on, !is_on);
}

// -- the warp ---------------------------------------------------------------------------------------------------------

std::string warp_choice(const json::Object& profile, const std::string& key)
{
   auto choice = std::ranges::find_if(words::kWarpChoices, [&](const auto& known) { return key == known.key; });
   return section(profile, kWarp).text_or(key, choice != words::kWarpChoices.end() ? choice->standard : "");
}

void set_warp_choice(json::Object& profile, const std::string& key, const std::string& value)
{
   auto choice = std::ranges::find_if(words::kWarpChoices, [&](const auto& known) { return key == known.key; });

   if (choice == words::kWarpChoices.end())
   {
      throw DocumentError(message("the warp has no ", json::repr(key)));
   }

   if (value != choice->standard && value != choice->other)
   {
      throw DocumentError(message(json::repr(key), " is one of ", choice->standard, ", ", choice->other));
   }

   change_section(profile, kWarp, [&](json::Object& warp)
   {
      set_or_remove(warp, key, value, value == choice->standard);
   });
}

std::vector<std::string> warp_hooks(const json::Object& profile, const std::string& key)
{
   std::vector<std::string> names;

   if (const json::Array* hooks = section(profile, kWarp).array(key))
   {
      std::ranges::transform(*hooks, std::back_inserter(names), hook_name);
   }

   return names;
}

void set_warp_hooks(json::Object& profile, const std::string& key, const std::vector<std::string>& names)
{
   json::Array hooks;

   for (const std::string& name : names)
   {
      hooks.add(written(name, hook_list(key).are_conditions ? words::kHookIf : words::kHook));
   }

   change_section(profile, kWarp, [&](json::Object& warp) { set_or_remove(warp, key, hooks, hooks.empty()); });
}

Hook warp_hook(const json::Object& profile, const std::string& key)
{
   return hook_in(section(profile, kWarp), key);
}

void set_warp_hook(json::Object& profile, const std::string& key, const Hook& name)
{
   change_section(profile, kWarp, [&](json::Object& warp)
   {
      set_hook(warp, key, name, key == kExit ? words::kHookIf : words::kHook);
   });
}

int64_t load_frames(const json::Object& profile)
{
   return std::max<int64_t>(0, section(profile, kWarp).integer(kLoadFrames, 0));
}

void set_load_frames(json::Object& profile, int64_t frames)
{
   constexpr int kDecimal = 10;

   if (frames < 0 || frames > words::kMostFrames)
   {
      throw DocumentError(message("load frames: 0 to ", words::kMostFrames));
   }

   change_section(profile, kWarp, [&](json::Object& warp)
   {
      int64_t last = 0;

      for (const std::string& key : section(warp, kOnLoadFrame).keys())
      {
         last = std::max(last, whole_number(key, kDecimal).value_or(0));
      }

      if (last > frames)
      {
         throw DocumentError(message("covered frame ", last, " has a hook: clear it first"));
      }

      set_or_remove(warp, kLoadFrames, frames, frames == 0);
   });
}

Hook load_frame_hook(const json::Object& profile, int64_t frame)
{
   return hook_in(section(section(profile, kWarp), kOnLoadFrame), std::to_string(frame));
}

void set_load_frame_hook(json::Object& profile, int64_t frame, const Hook& name)
{
   int64_t frames = load_frames(profile);

   if (frame < 1 || frame > frames)
   {
      throw DocumentError(message("a covered frame is 1 to the load frames (", frames, ")"));
   }

   change_section(profile, kWarp, [&](json::Object& warp)
   {
      change_section(warp, kOnLoadFrame, [&](json::Object& hooks)
      {
         set_hook(hooks, std::to_string(frame), name, words::kHook);

         // In the order of the frames, as a reader expects.
         json::Object sorted;

         for (int64_t i = 1; i <= frames; i++)
         {
            if (const json::Value* hook = hooks.find(std::to_string(i)))
            {
               sorted.set(std::to_string(i), *hook);
            }
         }

         hooks = sorted;
      });
   });
}

FadeIn fade_in(const json::Object& profile)
{
   const json::Object& given = section(section(profile, kWarp), kFadeIn);
   return {hook_in(given, kWhen), given.integer(kStep, 1)};
}

void set_fade_in(json::Object& profile, const FadeIn& wanted)
{
   bool is_none = !wanted.condition || wanted.condition->empty();

   if (!is_none && (wanted.step < 1 || wanted.step > words::kFullFade))
   {
      throw DocumentError(message("the slow fade-in's step: 1 to ", words::kFullFade));
   }

   change_section(profile, kWarp, [&](json::Object& warp)
   {
      if (is_none)
      {
         warp.remove(kFadeIn);
      }
      else
      {
         warp.set(kFadeIn, json::Object{{kWhen, written(*wanted.condition, words::kHookIf)}, {kStep, wanted.step}});
      }
   });
}

bool field_runs(const json::Object& profile)
{
   const bool* flag = section(profile, kWarp).get(kFieldRuns).flag();
   return flag != nullptr && *flag;
}

void set_field_runs(json::Object& profile, bool is_on)
{
   change_section(profile, kWarp, [&](json::Object& warp) { set_or_remove(warp, kFieldRuns, is_on, !is_on); });
}

Hook warp_starting(const json::Object& profile)
{
   return warp_hook(profile, kStarting);
}

void set_warp_starting(json::Object& profile, const Hook& name)
{
   change_section(profile, kWarp, [&](json::Object& warp) { set_hook(warp, kStarting, name, words::kWarpStart); });
}

// -- the step events --------------------------------------------------------------------------------------------------

std::vector<Step> steps(const json::Object& profile)
{
   std::vector<Step> found;
   const json::Object* given = profile.child(kSteps);
   json::Value order = given != nullptr ? given->get(kOrder) : json::Value(json::Array::of(words::standard_steps()));

   for (const json::Value& item : order.array() != nullptr ? *order.array() : json::Array())
   {
      if (item.text() != nullptr)
      {
         found.push_back({*item.text(), {}});
      }
      else if (item.object() != nullptr && item.object()->size() == 1)
      {
         const auto& [key, hook] = *item.object()->begin();
         found.push_back({key, hook_name(hook)});
      }
   }

   return found;
}

size_t add_step(json::Object& profile, const Step& step)
{
   std::vector<Step> order = steps(profile);
   auto same = std::ranges::find(order, step.item, &Step::item);
   size_t place = static_cast<size_t>(same - order.begin());

   if (step.item == kEvent && same != order.end())
   {
      *same = step;
   }
   else if (!step.hook && same != order.end())
   {
      throw DocumentError(message(json::repr(step.item), " is already in the step events"));
   }
   else
   {
      place = order.size();
      order.push_back(step);
   }

   write_steps(profile, order, no_step_on(profile));
   return place;
}

void remove_step(json::Object& profile, size_t place)
{
   std::vector<Step> order = steps(profile);

   if (place >= order.size())
   {
      throw DocumentError(message("no step item ", place + 1));
   }

   if (order[place].item == kEvent)
   {
      throw DocumentError("the field's event is taken exactly once: move it, or give it a hook");
   }

   order.erase(order.begin() + static_cast<std::ptrdiff_t>(place));
   write_steps(profile, order, no_step_on(profile));
}

size_t move_step(json::Object& profile, size_t place, int step)
{
   std::vector<Step> order = steps(profile);

   if (place >= order.size() || (step < 0 ? place == 0 : place + 1 == order.size()))
   {
      return place;
   }

   size_t other = step < 0 ? place - 1 : place + 1;
   std::swap(order[place], order[other]);
   write_steps(profile, order, no_step_on(profile));
   return other;
}

std::vector<std::string> no_step_on(const json::Object& profile)
{
   return section(profile, kSteps).texts(kNoStep);
}

void set_no_step_on(json::Object& profile, const std::vector<std::string>& kinds)
{
   write_steps(profile, steps(profile), kinds);
}

// -- scripts and input ------------------------------------------------------------------------------------------------

Hook script_hook(const json::Object& profile, const std::string& key)
{
   return hook_in(section(profile, kScripts), key);
}

void set_script_hook(json::Object& profile, const std::string& key, const Hook& name)
{
   std::string_view prefix = key == kStart ? words::kScriptStart : key == kStop ? words::kHookIf : words::kHook;
   change_section(profile, kScripts, [&](json::Object& scripts) { set_hook(scripts, key, name, prefix); });
}

Hook cell_hook(const json::Object& profile, const std::string& key)
{
   return hook_in(section(profile, kCells), key);
}

void set_cell_hook(json::Object& profile, const std::string& key, const Hook& name)
{
   auto hook = std::ranges::find_if(words::kCellHooks, [&](const words::CellHook& known) { return key == known.key; });

   if (hook == words::kCellHooks.end())
   {
      throw DocumentError(message("the map edits have no hook ", json::repr(key)));
   }

   change_section(profile, kCells, [&](json::Object& cells) { set_hook(cells, key, name, hook->prefix); });
}

bool spotters_stop(const json::Object& profile)
{
   return section(profile, kScripts).get(kSpottersStop).is_truthy();
}

void set_spotters_stop(json::Object& profile, bool is_on)
{
   change_section(profile, kScripts, [&](json::Object& scripts)
   {
      set_or_remove(scripts, kSpottersStop, is_on, !is_on);
   });
}

Hook intent(const json::Object& profile)
{
   return hook_in(profile, kIntent);
}

void set_intent(json::Object& profile, const Hook& name)
{
   set_hook(profile, kIntent, name, words::kIntent);
}

} // namespace jasper::field_sections
