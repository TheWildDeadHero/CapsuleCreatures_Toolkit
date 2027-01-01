/// @file
/// See logic_sources.h.
#include "compilers/battles/logic_sources.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/effects/effect_error.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_parser.h"
#include "files.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kHandlers = "handlers";
constexpr const char* kPoint = "point";
constexpr const char* kFieldCondition = "field_condition";

LogicSources::OwnerKey key_of(const json::Object& owner)
{
   const json::Object& named = effects::child_of(owner, "owner");
   return {effects::text_of(named, "kind"), effects::text_of(named, "name")};
}

void check(const json::Object& owner, const std::string& file)
{
   auto [kind, name] = key_of(owner);
   std::vector<std::string> kinds = mapped(LogicSources::kinds(), [](const auto& one) { return one.first; });
   const std::vector<std::string>& hooks = LogicSources::global_hooks();

   if (kind != effects::hooks::kGlobal && !contains(kinds, kind))
   {
      refuse(file, ": ", kind, " ", quote(name), ": a battle's .ceffect holds ", join(kinds, ", "), ", ",
             effects::hooks::kGlobal, " owners");
   }

   bool is_wrong = std::ranges::any_of(owner.objects(kHandlers), [&](const json::Object* handler)
   {
      return position(hooks, handler->get("on")) < 0;
   });

   if (kind == effects::hooks::kGlobal && is_wrong)
   {
      refuse(file, ": global ", quote(name), ": a battle runs a global owner's ", join(hooks, ", "),
             " handlers only (no other hook, point or sub)");
   }
}

} // namespace

const std::vector<std::pair<std::string, std::string>>& LogicSources::kinds()
{
   static const std::vector<std::pair<std::string, std::string>> kKinds = {
      {"move", "moves"},
      {"passive", "passives"},
      {"item", "items"},
      {"status", "statuses"},
      {"weather", "weathers"},
      {"volatile", "volatiles"},
      {"side_condition", "side_conditions"},
      {kFieldCondition, "field_conditions"},
   };
   return kKinds;
}

const std::string& LogicSources::list_of_kind(const std::string& kind)
{
   int place = place_of_first(kinds(), [&](const auto& one) { return one.first == kind; });
   return at(kinds(), place).second;
}

const std::vector<std::string>& LogicSources::global_hooks()
{
   static const std::vector<std::string> kHooks = {effects::hooks::kEncounter, effects::hooks::kEncounterMade,
                                                   effects::hooks::kSteps, effects::hooks::kCombine, "hatch"};
   return kHooks;
}

LogicSources LogicSources::load(const json::Value& paths, const std::filesystem::path& folder,
                                const std::string& where, BattleSource& source)
{
   LogicSources found;

   if (paths.is_null())
   {
      return found;
   }

   if (paths.array() == nullptr || paths.array()->texts().size() != paths.array()->size())
   {
      refuse(where, ": effects must be a list of .ceffect paths");
   }

   for (const std::string& name : paths.array()->texts())
   {
      found.read(source.read_effects(real_path(folder / name), name, where), name, where);
   }

   for (const json::Value& owner : found.given_)
   {
      found.split(owner);
   }

   return found;
}

void LogicSources::read(const std::string& text, const std::string& name, const std::string& where)
{
   effects::ParsedLogic parsed;

   try
   {
      parsed = effects::parse_logic(text, name);
   }
   catch (const effects::EffectError& error)
   {
      refuse(where, ": ", error.what());
   }

   positions_.insert(parsed.positions.begin(), parsed.positions.end());

   for (const json::Value& owner : effects::list_of(object_in(parsed.tree), "owners"))
   {
      if (owner.object() == nullptr || !owner.object()->contains("owner"))
      {
         continue;
      }

      check(*owner.object(), name);
      given_.push_back(owner);

      for (const json::Object* handler : owner.object()->objects(kHandlers))
      {
         files_[handler] = name;
      }
   }

   trees_.push_back(std::move(parsed.tree));
}

void LogicSources::split(const json::Value& owner)
{
   OwnerKey key = key_of(*owner.object());
   const auto& [kind, name] = key;

   if (logic_.contains(key))
   {
      refuse(kind, " ", quote(name), " has logic twice");
   }

   json::Array others;
   std::vector<json::Value>& points = points_[key];

   for (const json::Value& handler : list_of(*owner.object(), kHandlers))
   {
      if (handler.object() == nullptr)
      {
         continue;
      }

      if (handler.object()->contains(kPoint))
      {
         points.push_back(handler);
      }
      else
      {
         others.add(handler);
      }
   }

   if (!points.empty() && kind == kFieldCondition)
   {
      refuse(kind, " ", quote(name), ": field conditions have no point source (point handlers belong to passives, "
             "items, statuses, weathers, moves, volatiles and side conditions)");
   }

   json::Object kept = *owner.object();
   kept.set(kHandlers, std::move(others));
   logic_[key] = std::move(kept);
   owners_.push_back(std::move(key));
}

const json::Object* LogicSources::find(const std::string& kind, const std::string& name) const
{
   auto found = logic_.find({kind, name});
   return found != logic_.end() ? found->second.object() : nullptr;
}

json::Value LogicSources::value_of(const std::string& kind, const std::string& name) const
{
   auto found = logic_.find({kind, name});
   return found != logic_.end() ? found->second : json::Value();
}

std::vector<json::Value> LogicSources::points_of(const std::string& kind, const std::string& name) const
{
   auto found = points_.find({kind, name});
   return found != points_.end() ? found->second : std::vector<json::Value>();
}

const std::vector<LogicSources::OwnerKey>& LogicSources::owners() const
{
   return owners_;
}

const effects::Positions& LogicSources::positions() const
{
   return positions_;
}

const effects::NodeFiles& LogicSources::files() const
{
   return files_;
}

} // namespace jasper::battles
