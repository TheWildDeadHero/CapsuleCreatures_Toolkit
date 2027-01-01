/// @file
/// See point_handlers.h.
#include "battles/content/point_handlers.h"

#include <algorithm>

#include "battles/battle_entries.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_parts.h"
#include "battles/logic/logic_references.h"
#include "battles/pipelines.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/effects/effect_parser.h"
#include "text.h"

namespace jasper::battle_edits::point_handlers
{

namespace
{

constexpr const char* kKey = "handlers";
constexpr const char* kPoint = "point";
constexpr const char* kCode = "code";
constexpr const char* kSideCondition = "side_condition";
constexpr const char* kSide = "side";
constexpr const char* kLabel = "Point handler";
constexpr const char* kNoCode = "a point handler has code ({ ... } after the point)";

std::string kind_of(const std::string& list)
{
   const auto& owners = logic_references::point_owners();
   int place = place_of_first(owners, [&](const auto& one) { return one.first == list; });

   if (place < 0)
   {
      deny("unknown list ", json::repr(list), " (lists with point handlers: ",
           names_joined(owners, [](const auto& one) { return one.first; }), ")");
   }

   return at(owners, place).second;
}

bool is_in_manifest(const std::string& list)
{
   kind_of(list);
   return contains(in_manifest(), list);
}

std::string id_of(const Owner& owner)
{
   return kind_of(owner.list) + ":" + owner.name;
}

const json::Object& entry(const BattleProject& project, const Owner& owner)
{
   return battle_entries::entry(project, owner.list, owner.name);
}

json::Object& edit_entry(const BattleProject& project, const Owner& owner)
{
   return battle_entries::edit_entry(project, owner.list, owner.name);
}

/// The places of the point handlers among all the handlers of a tree.
std::vector<int> places_in(const json::Object& tree)
{
   std::vector<int> found;
   const json::Array* all = tree.array(kKey);

   for (int i = 0; all != nullptr && i < count_of(*all); i++)
   {
      const json::Object* one = (*all)[static_cast<size_t>(i)].object();

      if (one != nullptr && one->contains(kPoint))
      {
         found.push_back(i);
      }
   }

   return found;
}

std::string code_of(const json::Object& member)
{
   std::string text = logic_parts::handler_text(member);
   std::string head = message("point ", member.text_or(kPoint, ""), " ");
   return text.starts_with(head) ? text.substr(head.size()) : text;
}

json::Object written(const PointHandler& handler)
{
   return {{kPoint, handler.point}, {kCode, trimmed(handler.code)}};
}

void check_entry(const BattleProject& project, const Owner& owner)
{
   if (!contains(names(project.data_of(owner.list), owner.list), owner.name))
   {
      deny("no ", kind_of(owner.list), " ", json::repr(owner.name), " in ", owner.list);
   }
}

PointHandler handler_at(const BattleProject& project, const Owner& owner, int index)
{
   std::vector<PointHandler> all = of(project, owner);

   if (index < 0 || index >= count_of(all))
   {
      deny(owner.name, " has no point handler ", index);
   }

   return at(all, index);
}

/// A handler as the logic holds it.
json::Object member_of(const Owner& owner, const PointHandler& handler)
{
   std::string text = message(kind_of(owner.list), " ", json::format_flat(owner.name), " {\n   point ", handler.point,
                              " ", trimmed(handler.code), "\n}\n");
   json::Value tree;

   try
   {
      tree = effects::parse_tree(text);
   }
   catch (const ManifestError& error)
   {
      throw DocumentError(error.what());
   }

   std::vector<const json::Object*> owners = tree.object()->objects("owners");
   std::vector<const json::Object*> handlers =
      owners.empty() ? std::vector<const json::Object*>() : owners[0]->objects(kKey);

   if (handlers.empty())
   {
      deny(kNoCode);
   }

   return *handlers[0];
}

json::Object check(const BattleProject& project, const Owner& owner, const PointHandler& handler, bool checks_point)
{
   std::string kind = kind_of(owner.list);

   if (handler.point.empty())
   {
      deny("a point handler names a point");
   }

   if (checks_point)
   {
      std::vector<std::string> offered = choices(project, owner.list);

      if (!contains(offered, handler.point))
      {
         deny(json::repr(handler.point), " is not a point a ", kind, " handles (points: ", or_none(offered), ")");
      }
   }

   if (!is_filled(handler.code))
   {
      deny(kNoCode);
   }

   return member_of(owner, handler);
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

const std::vector<std::string>& in_manifest()
{
   static const std::vector<std::string> kLists = {"passives", "items", "statuses", "weathers"};
   return kLists;
}

bool is_announced(const BattleProject& project, const Owner& owner)
{
   return !(entry(project, owner).get(kAnnounce) == json::Value(false));
}

std::vector<std::string> choices(const BattleProject& project, const std::string& list)
{
   std::string kind = kind_of(list) == kSideCondition ? kSide : kind_of(list);
   const json::Object* points = project.ruleset().data().child(pipelines::kPoints);
   std::vector<std::string> found;

   for (const std::string& name : points != nullptr ? points->keys() : std::vector<std::string>())
   {
      const json::Object* one = points->child(name);
      std::vector<std::string> sources = one != nullptr ? one->texts(pipelines::kSources) : std::vector<std::string>();

      if (std::ranges::any_of(sources, [&](const std::string& source)
          {
             return source == kind || source.ends_with("." + kind);
          }))
      {
         found.push_back(name);
      }
   }

   return found;
}

std::vector<PointHandler> of(const BattleProject& project, const Owner& owner)
{
   if (is_in_manifest(owner.list))
   {
      return mapped(entry(project, owner).objects(kKey), [](const json::Object* one)
      {
         return PointHandler{one->text_or(kPoint, ""), one->text_or(kCode, "")};
      });
   }

   check_entry(project, owner);

   if (!logic_owners::has(project, kind_of(owner.list), owner.name))
   {
      return {};
   }

   json::Object tree = logic_owners::tree_of(project, id_of(owner));
   return mapped(places_in(tree), [&](int place)
   {
      const json::Object& one = *(*tree.array(kKey))[static_cast<size_t>(place)].object();
      return PointHandler{one.text_or(kPoint, ""), code_of(one)};
   });
}

std::optional<std::string> problem_of(const Owner& owner, const PointHandler& handler)
{
   try
   {
      member_of(owner, handler);
      return std::nullopt;
   }
   catch (const DocumentError& error)
   {
      return error.what();
   }
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set_announced(const BattleProject& project, const Owner& owner, bool is_on)
{
   entry(project, owner);
   put(edit_entry(project, owner), kAnnounce, is_on ? json::Value() : json::Value(false));
}

int add(BattleProject& project, const Owner& owner, const PointHandler& handler, std::optional<int> at)
{
   json::Object made = check(project, owner, handler, true);

   if (is_in_manifest(owner.list))
   {
      entry(project, owner);
      return insert_entry(edit_entry(project, owner).array_or_new(kKey), written(handler), at);
   }

   check_entry(project, owner);

   if (!logic_owners::has(project, kind_of(owner.list), owner.name))
   {
      logic_owners::add(project, kind_of(owner.list), owner.name, std::nullopt, kLabel);
   }

   int place = 0;
   logic_owners::change(project, id_of(owner), kLabel, [&](json::Object& tree)
   {
      std::vector<int> points = places_in(tree);
      json::Array& all = tree.array_or_new(kKey);
      place = std::clamp(at.value_or(count_of(points)), 0, count_of(points));
      insert_entry(all, made, place < count_of(points) ? points[static_cast<size_t>(place)] : count_of(all));
   });
   return place;
}

void set(BattleProject& project, const Owner& owner, int index, const std::optional<std::string>& point,
         const std::optional<std::string>& code)
{
   PointHandler now = handler_at(project, owner, index);
   PointHandler next = {point.value_or(now.point), code.value_or(now.code)};
   json::Object made = check(project, owner, next, point.has_value());

   if (is_in_manifest(owner.list))
   {
      json::Object& given = *at(edit_objects(edit_entry(project, owner), kKey), index);
      given.set(kPoint, next.point);
      given.set(kCode, trimmed(next.code));
      return;
   }

   logic_owners::change(project, id_of(owner), kLabel, [&](json::Object& tree)
   {
      int place = at(places_in(tree), index);
      tree.edit_array(kKey)->edit(static_cast<size_t>(place)) = made;
   });
}

void remove(BattleProject& project, const Owner& owner, int index)
{
   handler_at(project, owner, index);

   if (!is_in_manifest(owner.list))
   {
      logic_owners::change(project, id_of(owner), kLabel, [&](json::Object& tree)
      {
         int place = at(places_in(tree), index);
         tree.edit_array(kKey)->remove_at(static_cast<size_t>(place));
      });
      return;
   }

   json::Object& live = edit_entry(project, owner);
   json::Array& list = *live.edit_array(kKey);
   list.remove_at(static_cast<size_t>(index));

   if (list.empty())
   {
      live.remove(kKey);
   }
}

bool move(BattleProject& project, const Owner& owner, int index, int by)
{
   int count = count_of(of(project, owner));
   int to = index + by;

   if (index < 0 || index >= count || to < 0 || to >= count)
   {
      return false;
   }

   auto exchange = [](json::Array& list, int first, int second)
   {
      json::Value held = list[static_cast<size_t>(first)];
      json::Value other = list[static_cast<size_t>(second)];
      list.edit(static_cast<size_t>(first)) = std::move(other);
      list.edit(static_cast<size_t>(second)) = std::move(held);
   };

   if (is_in_manifest(owner.list))
   {
      exchange(*edit_entry(project, owner).edit_array(kKey), index, to);
      return true;
   }

   logic_owners::change(project, id_of(owner), kLabel, [&](json::Object& tree)
   {
      std::vector<int> points = places_in(tree);
      exchange(*tree.edit_array(kKey), at(points, index), at(points, to));
   });
   return true;
}

} // namespace jasper::battle_edits::point_handlers
