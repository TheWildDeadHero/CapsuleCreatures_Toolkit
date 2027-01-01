/// @file
/// See logic_references.h.
#include "battles/logic/logic_references.h"

#include <functional>
#include <optional>
#include <set>

#include "battles/bench/scenario_files.h"
#include "battles/logic/logic_names.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_parts.h"
#include "battles/logic/logic_source.h"
#include "battles/logic/logic_walker.h"
#include "compilers/effects/effect_error.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_parser.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::logic_references
{

namespace
{

constexpr const char* kLine = " line ";
constexpr const char* kHandlers = "handlers";
constexpr const char* kPoint = "point";
constexpr const char* kCode = "code";

/// A point handler of a manifest as the owner it would be in a source.
std::optional<json::Object> owner_of(const std::string& kind, const std::string& name, const json::Object& handler)
{
   const std::string* point = handler.text(kPoint);
   const std::string* code = handler.text(kCode);

   if (point == nullptr || code == nullptr)
   {
      return std::nullopt;
   }

   try
   {
      std::string text = message(kind, " ", json::format_flat(name), " {\n   point ", *point, " ", *code, "\n}\n");
      json::Value tree = effects::parse_tree(text);
      const json::Array* owners = tree.object()->array("owners");
      const json::Object* owner = owners != nullptr && !owners->empty() ? (*owners)[0].object() : nullptr;
      const json::Array* handlers = owner != nullptr ? owner->array(kHandlers) : nullptr;
      return handlers != nullptr && !handlers->empty() ? std::optional(*owner) : std::nullopt;
   }
   catch (const effects::EffectError&)
   {
      return std::nullopt;
   }
}

/// Where a point handler stands in the manifests.
struct HandlerPlace
{
   std::string list;
   size_t entry;     ///< The place of its owner among the list's objects.
   size_t handler;   ///< Its place among the owner's.
};

/// A point handler that uses names.
struct PointCode
{
   HandlerPlace place;
   json::Object owner;
   std::vector<NameUse> uses;
};

std::vector<PointCode> codes_in_manifests(const BattleProject& project, const NameLists& names)
{
   json::Object data = project.merged();
   std::vector<PointCode> found;

   for (const auto& [list, kind] : point_owners())
   {
      std::vector<const json::Object*> entries = data.objects(list);

      for (size_t i = 0; i < entries.size(); i++)
      {
         const std::string* name = entries[i]->text(kName);

         if (name == nullptr)
         {
            continue;
         }

         std::vector<const json::Object*> handlers = entries[i]->objects(kHandlers);

         for (size_t j = 0; j < handlers.size(); j++)
         {
            std::optional<json::Object> owner = owner_of(kind, *name, *handlers[j]);

            if (!owner)
            {
               continue;
            }

            std::string where = message(kind, " ", *name, " (point ", *handlers[j]->text(kPoint), " handler)");
            LogicWalker walker(names, [&](const json::Object&) { return where; });
            std::vector<NameUse> uses = walker.uses_in(*owner);
            uses.erase(uses.begin());   // The first use is the owner's own name.
            found.push_back({.place = {.list = list, .entry = i, .handler = j}, .owner = std::move(*owner),
                             .uses = std::move(uses)});
         }
      }
   }

   return found;
}

/// Writes a point handler back from its owner.
void write(const BattleProject& project, const HandlerPlace& place, const json::Object& owner)
{
   const json::Object* member = (*owner.array(kHandlers))[0].object();
   json::Object* entry = edit_objects(project.live(place.list), place.list)[place.entry];
   json::Object* handler = edit_objects(*entry, kHandlers)[place.handler];
   handler->set(kPoint, member->get(kPoint));
   handler->set(kCode, effects::point_code(*member));
}

/// The names an owner of a source uses.
std::vector<NameUse> uses_in(const LogicSource& source, const LogicSource::Owner& owner, const NameLists& names)
{
   LogicWalker walker(names, [&](const json::Object& node)
   {
      auto place = source.positions.find(&node);
      return place == source.positions.end()
             ? std::string()
             : message(source.file, ": ", owner.span.kind, " ", owner.span.name, kLine, place->second.line);
   });

   return walker.uses_in(*owner.node);
}

} // namespace

const std::vector<std::pair<std::string, std::string>>& point_owners()
{
   static const std::vector<std::pair<std::string, std::string>> kOwners = {
      {"passives", "passive"}, {"items", "item"}, {"statuses", "status"}, {"weathers", "weather"}, {"moves", "move"},
      {"volatiles", "volatile"}, {"side_conditions", "side_condition"},
   };
   return kOwners;
}

std::vector<std::string> follow(const BattleProject& project, const std::vector<std::string>& lists,
                                const std::string& old, const NewName& name, const std::string& label)
{
   NameLists names = logic_names::lists(project);
   std::vector<std::string> found;

   auto follows = [&](json::Object& owner, const std::vector<NameUse>& uses)
   {
      bool is_changed = false;

      for (const NameUse& use : uses)
      {
         if (use.list && contains(lists, *use.list) && use.name == old)
         {
            found.push_back(use.where);

            if (name)
            {
               set_name(owner, use, *name);
               is_changed = true;
            }
         }
      }

      return is_changed;
   };

   for (PointCode& code : codes_in_manifests(project, names))
   {
      if (follows(code.owner, code.uses))
      {
         write(project, code.place, code.owner);
      }
   }

   for (const SharedSource& source : logic_sources::all(project))
   {
      std::map<size_t, std::optional<std::string>> changed;

      for (size_t i = 0; i < source->owners.size(); i++)
      {
         json::Object owner = *source->owners[i].node;

         if (follows(owner, uses_in(*source, source->owners[i], names)))
         {
            changed[i] = logic_parts::owner_text(owner);
         }
      }

      if (!changed.empty())
      {
         logic_owners::write(*source->document, source->splice(changed), label + " (logic)");
      }
   }

   if (name)
   {
      // The bench scenarios follow in the same step; they are not counted, being no logic.
      for (const std::string& list : lists)
      {
         scenario_files::follow(project, list, old, *name, label);
      }
   }

   return found;
}

std::vector<std::string> users(const BattleProject& project, const std::string& list, const std::string& name)
{
   return per_owner(follow(project, {list}, name));
}

std::map<std::string, int> counts(const BattleProject& project, const std::string& list)
{
   NameLists names = logic_names::lists(project);
   std::map<std::string, int> found;

   auto count = [&](const std::vector<NameUse>& uses)
   {
      for (const NameUse& use : uses)
      {
         if (use.list == list)
         {
            found[use.name]++;
         }
      }
   };

   for (const SharedSource& source : logic_sources::all(project))
   {
      for (const LogicSource::Owner& owner : source->owners)
      {
         count(uses_in(*source, owner, names));
      }
   }

   for (const PointCode& code : codes_in_manifests(project, names))
   {
      count(code.uses);
   }

   return found;
}

std::vector<std::string> per_owner(const std::vector<std::string>& places)
{
   std::vector<std::string> owners;

   for (const std::string& place : places)
   {
      size_t line = place.rfind(kLine);
      owners.push_back(line == std::string::npos || line == 0 ? place : place.substr(0, line));
   }

   return distinct(owners);
}

} // namespace jasper::battle_edits::logic_references
