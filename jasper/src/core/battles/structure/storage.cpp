/// @file
/// See storage.h.
#include "battles/structure/storage.h"

#include <algorithm>

#include "battles/structure/guarded.h"
#include "battles/targets.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/storage_compiler.h"
#include "text.h"

namespace jasper::battle_edits::storage
{

namespace
{

using battles::StorageInfo;

constexpr const char* kKey = "storage";
constexpr const char* kNames = "names";

const json::Object* given(const BattleProject& project)
{
   return project.structure().data().child(kKey);
}

json::Object& live(const BattleProject& project)
{
   return *project.structure().edit_data().edit_child(kKey);
}

void check_stated(const BattleProject& project)
{
   if (!is_stated(project))
   {
      deny("the structure states no storage boxes: enable them first");
   }
}

int64_t whole(int64_t value, const std::string& field)
{
   if (value < 1)
   {
      deny(field, ": 1 or more (got ", value, ")");
   }

   return value;
}

std::string numbered(const std::string& text, int64_t number)
{
   return replaced(text, StorageInfo::kNumber, std::to_string(number));
}

void set_names(const BattleProject& project, const json::Value& names)
{
   check_stated(project);
   guarded(project, [&] { put(live(project), kNames, names.is(StorageInfo::kDefaultNames) ? json::Value() : names); });
}

} // namespace

bool is_stated(const BattleProject& project)
{
   return given(project) != nullptr;
}

std::pair<int64_t, int64_t> sizes(const BattleProject& project)
{
   const json::Object* boxes = given(project);
   return boxes != nullptr ? std::pair(boxes->integer(kCount, 0), boxes->integer(kSize, 0))
                           : std::pair(int64_t{0}, int64_t{0});
}

std::optional<std::string> pattern(const BattleProject& project)
{
   const json::Object* boxes = given(project);
   json::Value names = boxes != nullptr ? boxes->get(kNames) : json::Value();

   if (names.is_null())
   {
      return StorageInfo::kDefaultNames;
   }

   return names.text() != nullptr ? std::optional(*names.text()) : std::nullopt;
}

std::vector<std::string> names(const BattleProject& project)
{
   std::vector<std::string> found;

   if (std::optional<std::string> text = pattern(project))
   {
      for (int64_t number = 1; number <= sizes(project).first; number++)
      {
         found.push_back(numbered(*text, number));
      }

      return found;
   }

   const json::Array* list = given(project)->array(kNames);
   return list != nullptr ? mapped(*list, battles::shown) : found;
}

void enable(const BattleProject& project, int64_t count, int64_t size)
{
   if (is_stated(project))
   {
      deny("the structure states storage boxes already");
   }

   json::Object made = {{kCount, whole(count, kCount)}, {kSize, whole(size, kSize)}};
   guarded(project, [&] { project.structure().edit_data().set(kKey, made); });
}

void disable(const BattleProject& project)
{
   check_stated(project);
   guarded(project, [&] { project.structure().edit_data().remove(kKey); });
}

void set(const BattleProject& project, const std::string& field, int64_t value)
{
   whole(value, field);
   check_stated(project);
   guarded(project, [&]
   {
      json::Object& boxes = live(project);
      boxes.set(field, value);
      json::Array* names = field == kCount ? boxes.edit_array(kNames) : nullptr;

      if (names != nullptr)
      {
         // Every box keeps its name; new ones get the usual one.
         for (int64_t number = static_cast<int64_t>(names->size()) + 1; number <= value; number++)
         {
            names->add(numbered(StorageInfo::kDefaultNames, number));
         }

         names->edit_all().resize(static_cast<size_t>(value));
      }
   });
}

void set_pattern(const BattleProject& project, const std::string& text)
{
   set_names(project, text);
}

void rename(const BattleProject& project, int box, const std::string& name)
{
   std::vector<std::string> all = names(project);

   if (box < 0 || box >= count_of(all))
   {
      deny("no box ", box, " (", all.size(), " boxes)");
   }

   all[static_cast<size_t>(box)] = trimmed(name);
   set_names(project, json::Array::of(all));
}

std::pair<std::string, bool> budget(const BattleProject& project)
{
   using battles::PlatformLimits;
   std::vector<std::string> platforms = project.targets();
   auto [count, size] = sizes(project);
   std::shared_ptr<const battles::BattleInfo> battle = project.compile(platforms[0]).battle;
   int64_t bytes = count * size * (battle ? battle->layout.bytes : 0);
   int boxes = targets::least(platforms, &PlatformLimits::max_boxes);
   int slots = targets::least(platforms, &PlatformLimits::max_box_slots);
   int room = targets::least(platforms, &PlatformLimits::max_storage_bytes);
   return {message(count, "/", boxes, " boxes, ", count * size, "/", slots, " slots, ", bytes, "/", room,
                   " B of records (", join(platforms, ", "), ")"),
           count > boxes || count * size > slots || bytes > room};
}

} // namespace jasper::battle_edits::storage
