/// @file
/// See point_handlers.h.
#include "compilers/battles/point_handlers.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/condition_logic.h"
#include "compilers/battles/inventory_compiler.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_error.h"
#include "compilers/effects/effect_parser.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kPoint = "point";
constexpr const char* kItems = "items";

const Keys kHandlerKeys = {kPoint, "code"};

/// Owners of point handlers.
struct OwnerWords
{
   std::string list;
   std::string source;   ///< What a ruleset calls them.
   std::string kind;     ///< What the effect language calls them.
};

const OwnerWords& words_of(const std::string& list)
{
   static const std::vector<OwnerWords> kWords = {
      {"passives", "passive", "passive"},
      {kItems, "item", "item"},
      {"statuses", "status", "status"},
      {"weathers", "weather", "weather"},
      {"moves", "move", "move"},
      {"volatiles", "volatile", "volatile"},
      {"side_conditions", "side", "side_condition"},
   };
   return at(kWords, place_of_first(kWords, [&](const OwnerWords& one) { return one.list == list; }));
}

} // namespace

const Keys& PointHandlers::passive_keys()
{
   static const Keys kKeys = {"name", "handlers", "announce"};
   return kKeys;
}

PointHandlers::PointHandlers(const OrderedMap<RulePoint>& points, effects::Catalog catalog,
                             const LogicSources& sources) :
   points_(&points), catalog_(std::move(catalog)), sources_(&sources)
{
}

const std::string& PointHandlers::kind_of(const std::string& list)
{
   return words_of(list).kind;
}

std::vector<HolderInfo> PointHandlers::compile_holders(const json::Array& given, const std::string& list,
                                                       const std::string& where, const BattleTexts& texts)
{
   const Keys& keys = list == kItems ? inventory_compiler::item_keys() : passive_keys();
   std::vector<HolderInfo> found;

   for (const json::Object* entry : given.objects())
   {
      std::string place = message(where, ": ", list, "[", found.size(), "] (", shown(entry->get("name")), ")");
      const std::string& name = text_in(*entry, "name");
      check_keys(*entry, keys, place);
      int first = count_of(handlers);
      add_all(*entry, list, name, place);
      HolderInfo holder;
      holder.name = texts.text(name, place + ".name");
      holder.source_name = name;
      holder.announce = entry->get("announce", true).is_truthy();
      give(holder, first);
      holder.first_handler = first;
      found.push_back(std::move(holder));
   }

   return found;
}

void PointHandlers::give(LogicOwner& owner, int first) const
{
   owner.handler_count = count_of(handlers) - first;
   owner.first_handler = owner.handler_count > 0 ? first : 0;
   owner.point_mask = 0;

   for (auto one = handlers.begin() + first; one != handlers.end(); ++one)
   {
      owner.point_mask |= 1 << (one->hook - kPointBase);
   }
}

void PointHandlers::add_all(const json::Object& entry, const std::string& list, const std::string& name,
                            const std::string& place)
{
   json::Value given = entry.get("handlers", json::Array());

   if (given.array() == nullptr)
   {
      refuse(place, ".handlers must be a list");
   }

   for (size_t i = 0; i < given.array()->size(); i++)
   {
      add_written((*given.array())[i], list, name, message(place, ".handlers[", i, "]"));
   }

   add_sources(list, name, place);
}

void PointHandlers::add_sources(const std::string& list, const std::string& name, const std::string& place)
{
   for (const json::Value& node : sources_->points_of(kind_of(list), name))
   {
      add(*node.object(), list, name, message(place, ": .ceffect point ", node.object()->text_or(kPoint, "")));
   }
}

void PointHandlers::add_written(const json::Value& given, const std::string& list, const std::string& name,
                                const std::string& where)
{
   if (given.object() == nullptr || !given.object()->contains(kPoint))
   {
      refuse(where, ": a manifest handler is a point handler {\"point\": name, \"code\": text} (other logic belongs in "
             "the owner's .ceffect source)");
   }

   const json::Object& handler = check_keys(given, kHandlerKeys, where);

   if (handler.text(kPoint) == nullptr)
   {
      refuse(where, ": a point handler names its point");
   }

   if (handler.text("code") == nullptr)
   {
      refuse(where, ".code must be effect-language text (\"[when EXPR] { modify by 1.5; }\")");
   }

   const std::string& code = *handler.text("code");
   std::string text = message(kind_of(list), " ", condition_logic::quoted(name), " {\n   point ", *handler.text(kPoint),
                              " ", code, "\n}\n");
   json::Value tree;

   try
   {
      tree = effects::parse_tree(text, where);
   }
   catch (const effects::EffectError& error)
   {
      refuse(where, ": ", error.what());
   }

   const json::Array& owners = effects::list_of(object_in(tree), "owners");
   const json::Array& nodes = effects::list_of(object_in(effects::operand_of(owners, 0)), "handlers");
   const json::Object& node = object_in(effects::operand_of(nodes, 0));

   if (!node.contains(kPoint))
   {
      refuse(where, ": not a point handler: ", quote(code));
   }

   add(node, list, name, where);
}

void PointHandlers::add(const json::Object& node, const std::string& list, const std::string& name,
                        const std::string& where)
{
   const std::string& point = text_in(node, kPoint);
   const OwnerWords& words = words_of(list);
   const RulePoint* rule = points_->find(point);

   if (rule == nullptr)
   {
      refuse(where, ": unknown point ", quote(point), " (the ruleset's points: ", listed(points_->names()), ")");
   }

   bool has_source = std::ranges::any_of(rule->sources, [&](const std::string& one)
   {
      return one == words.source || one.ends_with("." + words.source);
   });

   if (!has_source)
   {
      refuse(where, ": point ", point, " has no ", words.source, " source (its sources: ", listed(rule->sources),
             "), so this handler would never run");
   }

   try
   {
      entries.push_back({{message(words.kind, " ", name, ": point ", point), point,
                          effects::Compiler::point_function(node, catalog_)},
                         list,
                         name});
   }
   catch (const effects::EffectError& error)
   {
      refuse(where, ": ", error.what());
   }

   handlers.push_back({kPointBase + rule->id, 0, count_of(entries) - 1});
}

} // namespace jasper::battles
