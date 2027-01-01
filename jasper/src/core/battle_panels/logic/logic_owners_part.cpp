/// @file
/// See logic_owners_part.h.
#include "battle_panels/logic/logic_owners_part.h"

#include <algorithm>
#include <map>

#include "battle_panels/fields.h"
#include "battle_panels/logic/effects_panel.h"
#include "battles/logic/logic_catalog.h"
#include "collections.h"
#include "compilers/effects/effect_hooks.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kAnyHook = "(any hook)";
constexpr const char* kNoLogic = "(no logic)";
constexpr const char* kAddLogic = "Add logic";

/// In front of the ids of the list's headings, which are not owners.
constexpr const char* kGroupMark = "group ";

enum Grouping
{
   kByKind,
   kByFile,
};

const std::vector<std::string>& groupings()
{
   static const std::vector<std::string> kGroupings = {"By kind", "By source file"};
   return kGroupings;
}

std::string title_of(const std::string& kind)
{
   static const std::map<std::string, std::string> kTitles = {
      {"move", "Moves"}, {"passive", "Passives"}, {"item", "Items"}, {"status", "Statuses"}, {"weather", "Weathers"},
      {"volatile", "Volatiles"}, {"side_condition", "Side conditions"}, {"field_condition", "Field conditions"},
      {"global", "Global rules"},
   };
   auto title = kTitles.find(kind);
   return title != kTitles.end() ? title->second : kind;
}

} // namespace

LogicOwnersPart::LogicOwnersPart(EffectsPanel& panel) : panel_(panel)
{
}

void LogicOwnersPart::forget()
{
   rows_.clear();
}

bool LogicOwnersPart::read(const BattleProject& battle)
{
   try
   {
      rows_ = logic_owners::all(battle);
      return true;
   }
   catch (const DocumentError&)
   {
      return false;
   }
}

const OwnerRow* LogicOwnersPart::row_of(const std::string& kind, const std::string& name) const
{
   auto found = std::ranges::find_if(rows_, [&](const OwnerRow& one) { return one.kind == kind && one.name == name; });
   return found != rows_.end() ? &*found : nullptr;
}

const OwnerRow* LogicOwnersPart::row_at(const std::string& file, int line) const
{
   const OwnerRow* found = nullptr;

   for (const OwnerRow& one : rows_)
   {
      found = one.file == file && one.line <= line ? &one : found;
   }

   return found;
}

std::optional<std::pair<std::string, std::string>> LogicOwnersPart::find(const BattleProject& battle,
                                                                         const std::string& wanted)
{
   read(battle);
   auto [kind, name] = split_once(wanted, ':');

   if (name.empty() || !contains(logic_owners::kinds(), kind))
   {
      name = wanted;
      auto row = std::ranges::find(rows_, name, &OwnerRow::name);

      if (row == rows_.end())
      {
         return std::nullopt;
      }

      kind = row->kind;
   }

   if (row_of(kind, name) == nullptr)
   {
      if (kind == effects::hooks::kGlobal || !contains(logic_owners::entry_names(battle, kind), name))
      {
         return std::nullopt;
      }

      only_with_logic_ = false;
      hook_.clear();
   }

   return std::pair(kind, name);
}

Node LogicOwnersPart::node(const BattleProject& battle)
{
   std::vector<std::string> hooks =
      mapped(logic_catalog::hooks(), [](const HookChoice& one) { return one.hook->name; });
   append(hooks, mapped(logic_catalog::points(battle), [](const PointChoice& one) { return one.name; }));
   hooks = distinct(hooks);
   hook_ = contains(hooks, hook_) ? hook_ : "";

   std::optional<EffectsPanel::Owner> owner = panel_.owner();
   bool has_logic = owner && row_of(owner->first, owner->second) != nullptr;
   return nodes::column({
      nodes::choice_at("", groupings(), grouping_, [this](int chosen)
      {
         grouping_ = chosen;
         panel_.refresh();
      }).with({.key = "grouping"}),
      nodes::check("Has logic", only_with_logic_, [this](bool is_on)
      {
         only_with_logic_ = is_on;
         panel_.refresh();
      }).with({.tip = "Off: every entry of the battle data; the ones without logic are grey"}),
      fields::optional_choice("", hooks, hook_.empty() ? std::nullopt : std::optional(hook_),
                              [this](const std::optional<std::string>& hook)
      {
         hook_ = hook.value_or("");
         panel_.refresh();
      }, kAnyHook).with({.key = "hook filter", .tip = "Only owners with a handler on this hook, phase or point"}),
      nodes::list(groups(battle), panel_.owner_id(), [this](const std::string& id) { choose(id); })
         .with({.key = "owners", .fills = true}),
      nodes::button(kAddLogic, [this] { add(); })
         .with({.tip = "Give the selected entry an empty logic block",
                .enabled = owner && !has_logic && panel_.is_read()}),
      nodes::button("Add global rule...", [this] { add_global(); })
         .with({.tip = "Logic of the game's own", .enabled = panel_.is_read()}),
      nodes::button("Remove logic", [this] { remove(); })
         .with({.tip = "Remove the selected owner's logic", .enabled = panel_.is_editable()}),
      nodes::button("Give to...", [this] { rename(); })
         .with({.tip = "Give this logic to another entry of the same kind", .enabled = panel_.is_editable()}),
   });
}

void LogicOwnersPart::choose(const std::string& id)
{
   if (!id.starts_with(kGroupMark))
   {
      auto [kind, name] = split_once(id, ':');
      panel_.show(kind, name);
   }
}

std::vector<LogicOwnersPart::Shown> LogicOwnersPart::shown(const BattleProject& battle) const
{
   using Members = decltype(logic_owners::member_names(battle));
   Members members = hook_.empty() || !panel_.is_read() ? Members() : logic_owners::member_names(battle);
   std::vector<Shown> found;

   for (const OwnerRow& one : rows_)
   {
      auto held = members.find({one.kind, one.name});

      if (hook_.empty() || (held != members.end() && contains(held->second, hook_)))
      {
         found.push_back({one.kind, one.name, one.file, one.handlers});
      }
   }

   if (only_with_logic_ || !hook_.empty())
   {
      return found;
   }

   for (const std::string& kind : logic_owners::kinds())
   {
      if (kind == effects::hooks::kGlobal)
      {
         continue;
      }

      for (const std::string& name : logic_owners::entry_names(battle, kind))
      {
         if (row_of(kind, name) == nullptr)
         {
            found.push_back({kind, name, std::nullopt, 0});
         }
      }
   }

   return found;
}

std::vector<ListEntry> LogicOwnersPart::groups(const BattleProject& battle) const
{
   bool by_file = grouping_ == kByFile;
   std::vector<Shown> all = shown(battle);
   std::vector<std::string> keys = logic_owners::kinds();

   if (by_file)
   {
      keys = mapped(battle.effects(), [](const auto& one) { return one.first; });
      keys.emplace_back(kNoLogic);
   }

   std::vector<ListEntry> made;

   for (const std::string& key : keys)
   {
      ListEntry group = {.id = kGroupMark + key, .text = by_file ? key : title_of(key)};

      for (const Shown& one : all)
      {
         if ((by_file ? one.file.value_or(kNoLogic) : one.kind) == key)
         {
            group.entries.push_back(entry_of(one, by_file));
         }
      }

      group.detail = std::to_string(group.entries.size());

      if (key != kNoLogic || !group.entries.empty())
      {
         made.push_back(std::move(group));
      }
   }

   return made;
}

ListEntry LogicOwnersPart::entry_of(const Shown& one, bool by_file) const
{
   return {.id = one.kind + ":" + one.name,
           .text = by_file ? one.kind + " " + one.name : one.name,
           .detail = one.file ? std::to_string(one.handlers) : "",
           .style = one.file ? TextStyle::Normal : TextStyle::Muted,
           .tip = one.file.value_or("no logic yet (Add logic)")};
}

void LogicOwnersPart::add()
{
   panel_.take_typed();

   if (std::optional<EffectsPanel::Owner> owner = panel_.owner())
   {
      panel_.edit(kAddLogic, [&] { logic_owners::add(panel_.project(), owner->first, owner->second); });
   }
}

void LogicOwnersPart::add_global()
{
   panel_.take_typed();
   panel_.ask_name("Add global rule", "", [this](const std::string& name)
   {
      if (panel_.edit(kAddLogic, [&] { logic_owners::add(panel_.project(), effects::hooks::kGlobal, name); }))
      {
         panel_.pick(message(effects::hooks::kGlobal, ":", name));
      }
   });
}

void LogicOwnersPart::remove()
{
   panel_.take_typed();
   panel_.edit("Remove logic", [&] { logic_owners::remove(panel_.project(), panel_.owner_id()); });
}

void LogicOwnersPart::rename()
{
   panel_.take_typed();

   if (!panel_.owner())
   {
      return;
   }

   auto [kind, name] = *panel_.owner();
   auto then = [this](const std::string& chosen) { give(chosen); };

   if (kind == effects::hooks::kGlobal)
   {
      panel_.ask_name("Rename global rule", name, then, "New name");
      return;
   }

   std::vector<std::string> free;

   for (const std::string& one : logic_owners::entry_names(panel_.project(), kind))
   {
      if (row_of(kind, one) == nullptr)
      {
         free.push_back(one);
      }
   }

   if (free.empty())
   {
      panel_.report(message("Give to: every ", kind, " has logic already"));
   }
   else
   {
      panel_.ask_one("Give logic to", message("The ", kind, " that gets ", name, "'s logic"), free, then);
   }
}

void LogicOwnersPart::give(const std::string& name)
{
   bool is_done = panel_.edit("Rename logic", [&]
   {
      logic_owners::rename(panel_.project(), panel_.owner_id(), name);
      panel_.renamed(name);
   });

   if (is_done)
   {
      panel_.pick(panel_.owner_id());
   }
}

} // namespace jasper::battle_edits::views
