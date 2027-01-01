/// @file
/// See draw_order_edits.h.
#include "world_edits/draw_order_edits.h"

#include <algorithm>
#include <tuple>

#include "compilers/movement_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/level_edits.h"

namespace jasper::draw_order_edits
{

namespace
{

constexpr int kPriorityShift = 8;

const std::vector<std::string> kFields = {kBase, "bias", "row_pixels", "rows", "row_step", "add", "wrap"};

json::Value missing(const std::string& field)
{
   return field == kBase ? json::Value(json::Array::repeat(0, Elevation::kCount))
                         : json::Value(DrawOrder::missing(field));
}

} // namespace

int Sprite::key() const
{
   return priority << kPriorityShift | sub_priority;
}

bool is_set(const json::Object& world)
{
   return world.child(kKey) != nullptr;
}

int64_t number(const json::Object& world, const std::string& field)
{
   int usual = DrawOrder::missing(field);
   return is_set(world) ? world.child(kKey)->integer(field, usual) : usual;
}

std::vector<int64_t> bases(const json::Object& world)
{
   const json::Array* given = is_set(world) ? world.child(kKey)->array(kBase) : nullptr;
   std::vector<int64_t> found;

   for (size_t i = 0; given != nullptr && i < given->size(); i++)
   {
      if (const int64_t* value = (*given)[i].integer())
      {
         found.push_back(*value);
      }
   }

   return given != nullptr ? found : std::vector<int64_t>(static_cast<size_t>(Elevation::kCount), 0);
}

void set(json::Object& world, const std::string& field, const json::Value& value)
{
   if (!contains(kFields, field))
   {
      throw DocumentError(message("the draw order rule has ", join(kFields, ", "), ", not ", json::repr(field)));
   }

   json::Object rule = is_set(world) ? *world.child(kKey) : json::Object();
   rule.set(field, value);
   DrawOrder::read(json::Object{{kKey, rule}});
   json::Object kept;

   for (const auto& [key, stated] : rule)
   {
      if (!(stated == missing(key)))
      {
         kept.set(key, stated);
      }
   }

   if (kept.empty())
   {
      world.remove(kKey);
   }
   else
   {
      world.set(kKey, std::move(kept));
   }
}

void set_base(json::Object& world, int elevation, int64_t value)
{
   std::vector<int64_t> all = bases(world);

   if (elevation < 0 || elevation >= static_cast<int>(all.size()))
   {
      throw DocumentError(message("elevation is 0-", all.size() - 1));
   }

   all[static_cast<size_t>(elevation)] = value;
   set(world, kBase, json::Array(std::vector<json::Value>(all.begin(), all.end())));
}

std::vector<Sprite> order(const json::Object& world, std::vector<Sprite> sprites)
{
   json::Object stated = is_set(world) ? *world.child(kKey) : json::Object();
   DrawOrder rule = *DrawOrder::read(json::Object{{kKey, stated}});
   std::vector<level_edits::Row> levels = level_edits::rows(world);

   for (Sprite& sprite : sprites)
   {
      auto level = static_cast<size_t>(sprite.elevation);
      int row = ((sprite.bottom + rule.bias) & rule.mask) >> rule.row_shift;
      int sum = rule.base[level % rule.base.size()] + (rule.rows - row) * rule.row_step + rule.add;
      sprite.priority = level < levels.size() ? static_cast<int>(levels[level].priority) : 0;
      sprite.sub_priority = sum & DrawOrder::kMaxByte;
   }

   std::ranges::stable_sort(sprites, [](const Sprite& a, const Sprite& b)
   {
      return std::tuple(a.key(), -a.bottom) < std::tuple(b.key(), -b.bottom);
   });
   return sprites;
}

} // namespace jasper::draw_order_edits
