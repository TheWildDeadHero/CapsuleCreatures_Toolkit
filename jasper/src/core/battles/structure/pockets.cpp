/// @file
/// See pockets.h.
#include "battles/structure/pockets.h"

#include "battles/battle_kinds.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/targets.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/inventory_compiler.h"
#include "text.h"

namespace jasper::battle_edits::pockets
{

namespace
{

using battle_kinds::kItems;
namespace compilers = battles::inventory_compiler;

constexpr const char* kPocket = "pocket";

void check_known(const BattleProject& project, const std::string& name)
{
   if (named(project.structure().data(), kKey, name) == nullptr)
   {
      deny("no pocket ", json::repr(name), " (pockets: ", or_none(names(project)), ")");
   }
}

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current = std::nullopt)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a pocket's name is a lower-case identifier (got ", json::repr(name), ")");
   }

   if (given != current && contains(names(project), given))
   {
      deny("there is already a pocket ", json::repr(given));
   }

   return given;
}

void compile(const BattleProject& project)
{
   for (const std::string& target : project.targets())
   {
      compilers::compile_pockets(manifests::strip(project.structure().data().get(kKey)),
                                 battles::PlatformLimits::of(target), "structure", project.texts());
   }
}

void change(const BattleProject& project, const std::function<void()>& change)
{
   guarded(project, change, [&] { compile(project); });
}

json::Array& live(const BattleProject& project)
{
   return project.structure().edit_data().array_or_new(kKey);
}

json::Object& edit_pocket(const BattleProject& project, const std::string& name)
{
   return *edit_named(project.structure().edit_data(), kKey, name);
}

void put_items(const BattleProject& project, const std::string& from, const std::optional<std::string>& to)
{
   for (json::Object* item : edit_objects(project.battle().edit_data(), kItems))
   {
      if (item->get(kPocket).is(from))
      {
         put(*item, kPocket, to);
      }
   }
}

} // namespace

std::vector<std::string> names(const BattleProject& project)
{
   return battle_edits::names(project.structure().data(), kKey);
}

std::vector<PocketRow> rows(const BattleProject& project)
{
   std::vector<PocketRow> found;
   int64_t first = 0;

   for (const json::Object* one : project.structure().data().objects(kKey))
   {
      if (one->text(kName) != nullptr)
      {
         const std::string& name = *one->text(kName);
         int64_t capacity = one->integer(kCapacity, 0);
         found.push_back({name, battles::shown(one->get(kLabel, name)), capacity,
                          one->integer(kQuantity, compilers::kDefaultQuantityMax),
                          one->text_or(kSort, compilers::sort_rules()[0]), first, count_of(users(project, name))});
         first += capacity;
      }
   }

   return found;
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> found;

   for (const json::Object* one : project.battle().data().objects(kItems))
   {
      if (one->get(kPocket).is(name))
      {
         found.push_back(one->text_or(kName, ""));
      }
   }

   return found;
}

void add(const BattleProject& project, const std::string& name, const std::optional<std::string>& label,
         int64_t capacity, std::optional<int> at)
{
   std::string given = check_name(project, name);
   int most = targets::least(project.targets(), &battles::PlatformLimits::max_pockets);

   if (count_of(names(project)) >= most)
   {
      deny("at most ", most, " pockets (the engine's limit on every target)");
   }

   json::Object entry = {{kName, given}};
   put(entry, kLabel, label == given ? std::nullopt : label);
   entry.set(kCapacity, capacity);
   change(project, [&] { insert_entry(live(project), entry, at); });
}

void remove(const BattleProject& project, const std::string& name)
{
   check_known(project, name);

   if (std::vector<std::string> held = users(project, name); !held.empty())
   {
      deny("pocket ", json::repr(name), " holds ", join(held, ", "), ": move them to another pocket first");
   }

   change(project, [&]
   {
      json::Array& list = live(project);
      list.remove_at(static_cast<size_t>(place_of_named(list, name)));
   });
}

void rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   check_known(project, old);
   std::string now = check_name(project, name, old);

   if (now != old)
   {
      change(project, [&]
      {
         put_items(project, old, now);
         edit_pocket(project, old).set(kName, now);
      });
   }
}

void move(const BattleProject& project, const std::string& name, int by)
{
   check_known(project, name);
   int to = index_of(names(project), name) + by;

   if (to >= 0 && to < count_of(names(project)))
   {
      change(project, [&]
      {
         json::Array& list = live(project);
         move_entry(list, place_of_named(list, name), by);
      });
   }
}

void set(const BattleProject& project, const std::string& name, const std::string& field, const json::Value& value)
{
   check_known(project, name);

   if (field == kSort && (value.text() == nullptr || !contains(compilers::sort_rules(), *value.text())))
   {
      deny("sort: one of ", join(compilers::sort_rules(), ", "), " (got ", json::repr(value), ")");
   }

   json::Value usual = field == kLabel ? json::Value(name)
                       : field == kQuantity ? json::Value(compilers::kDefaultQuantityMax)
                       : field == kSort ? json::Value(compilers::sort_rules()[0]) : json::Value();
   change(project, [&] { put(edit_pocket(project, name), field, value == usual ? json::Value() : value); });
}

void move_items(const BattleProject& project, const std::string& from, const std::optional<std::string>& to)
{
   check_known(project, from);

   if (to)
   {
      check_known(project, *to);
   }

   change(project, [&] { put_items(project, from, to); });
}

std::pair<std::string, bool> budget(const BattleProject& project)
{
   std::vector<std::string> targets = project.targets();
   int count = count_of(names(project));
   int64_t slots = 0;

   for (const PocketRow& row : rows(project))
   {
      slots += row.capacity;
   }

   int most = targets::least(targets, &battles::PlatformLimits::max_pockets);
   int room = targets::least(targets, &battles::PlatformLimits::max_bag_slots);
   return {message(count, "/", most, " pockets, ", slots, "/", room, " bag slots (", join(targets, ", "), ")"),
           count > most || slots > room};
}

} // namespace jasper::battle_edits::pockets
