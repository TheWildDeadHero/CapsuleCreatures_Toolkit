/// @file
/// See level_edits.h.
#include "world_edits/level_edits.h"

#include <algorithm>
#include <charconv>

#include "compilers/movement_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::level_edits
{

namespace
{

constexpr const char* kPriorities = "elevation_priority";

const std::vector<std::string> kFields = {"meets", "on_arrive", "priority"};

/// The engine's rule as levels, with the sprite priorities older worlds give.
json::Array defaults(const json::Object& world)
{
   std::vector<int> priorities;
   const json::Array* given = world.array(kPriorities);

   for (size_t i = 0; given != nullptr && i < given->size(); i++)
   {
      if (const int64_t* number = (*given)[i].integer())
      {
         priorities.push_back(static_cast<int>(*number));
      }
   }

   bool are_usable = given != nullptr && given->size() == static_cast<size_t>(Elevation::kCount) &&
                     priorities.size() == given->size();
   return Elevation::defaults(are_usable ? priorities : std::vector<int>());
}

/// The world's levels, written out when it had none of its own.
json::Array& levels(json::Object& world)
{
   if (world.array(kKey) == nullptr)
   {
      world.set(kKey, defaults(world));
      world.remove(kPriorities);
   }

   return *world.edit_array(kKey);
}

json::Object& level_of(json::Object& world, int level)
{
   if (level < 0 || level >= Elevation::kCount)
   {
      throw DocumentError(message("levels are 0-", Elevation::kCount - 1, ", got ", level));
   }

   json::Array& all = levels(world);
   auto index = static_cast<size_t>(level);
   json::Object* found = index < all.size() ? all.edit(index).edit_object() : nullptr;

   if (found == nullptr)
   {
      throw DocumentError(message("level ", level, " is not an object"));
   }

   return *found;
}

/// A text that is a whole number as one.
json::Value number_if_any(const json::Value& value)
{
   if (const std::string* text = value.text())
   {
      int64_t number = 0;
      const char* end = text->data() + text->size();
      auto [rest, problem] = std::from_chars(text->data(), end, number);
      return problem == std::errc() && rest == end ? json::Value(number) : value;
   }

   return value;
}

} // namespace

std::optional<std::string> problem(const json::Object& world)
{
   try
   {
      VehicleClass::read(world);
      Elevation::read(world);
      return std::nullopt;
   }
   catch (const StudioError& e)
   {
      return e.what();
   }
}

void guarded(json::Object& world, const std::function<void()>& change)
{
   bool had_problem = problem(world).has_value();
   change();

   if (std::optional<std::string> found = problem(world); found && !had_problem)
   {
      throw DocumentError(*found);
   }
}

bool are_default(const json::Object& world)
{
   return world.array(kKey) == nullptr;
}

std::vector<Row> rows(const json::Object& world)
{
   json::Array listed = world.array(kKey) != nullptr ? *world.array(kKey) : defaults(world);
   std::vector<Elevation> compiled;

   try
   {
      compiled = Elevation::read(world);
   }
   catch (const StudioError&)
   {
      // The rows show what is written, without what it comes to.
   }

   std::vector<Row> made;

   for (size_t i = 0; i < static_cast<size_t>(Elevation::kCount); i++)
   {
      json::Object level = i < listed.size() && listed[i].object() != nullptr ? *listed[i].object() : json::Object();
      Row row = {json::words(level.get("name")),
                 level.get("meets", Elevation::kSame),
                 level.text_or("on_arrive", Elevation::kTake),
                 level.integer("priority", Elevation::kDefaultPriority),
                 {}};

      for (int other = 0; !compiled.empty() && other < Elevation::kCount; other++)
      {
         if (compiled[i].meets >> other & 1)
         {
            row.met.push_back(other);
         }
      }

      made.push_back(std::move(row));
   }

   return made;
}

void set(json::Object& world, int level, const std::string& field, const json::Value& value)
{
   if (!contains(kFields, field))
   {
      throw DocumentError(message("a level's fields are ", join(kFields, ", "), " (its name: rename_level())"));
   }

   guarded(world, [&] { level_of(world, level).set(field, value); });
}

void rename(json::Object& world, int level, const std::string& given)
{
   std::string name = trimmed(given);

   if (name.empty())
   {
      throw DocumentError("level names can't be empty");
   }

   json::Value old = level_of(world, level).get("name");

   if (old.is(name))
   {
      return;
   }

   guarded(world, [&]
   {
      json::Array& all = levels(world);

      for (size_t i = 0; i < all.size(); i++)
      {
         json::Object* other = all.edit(i).edit_object();

         if (json::Array* meets = other != nullptr ? other->edit_array("meets") : nullptr)
         {
            std::ranges::replace(meets->edit_all(), old, json::Value(name));
         }
      }

      level_of(world, level).set("name", name);
   });
}

json::Value typed_meets(const std::string& given)
{
   std::string text = trimmed(given);

   if (text == Elevation::kAll || text == Elevation::kSame)
   {
      return text;
   }

   json::Value value;

   try
   {
      value = json::parse(text);
   }
   catch (const StudioError&)
   {
      json::Array names;

      for (const std::string& part : split(text, ','))
      {
         if (std::string name = trimmed(part); !name.empty())
         {
            names.add(name);
         }
      }

      value = names;
   }

   if (json::Array* listed = value.edit_array())
   {
      std::ranges::transform(listed->edit_all(), listed->edit_all().begin(), number_if_any);
   }

   return value;
}

} // namespace jasper::level_edits
