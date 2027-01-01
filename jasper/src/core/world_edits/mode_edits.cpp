/// @file
/// See mode_edits.h.
#include "world_edits/mode_edits.h"

#include <algorithm>
#include <array>
#include <regex>

#include "compilers/movement_rules.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"
#include "world_edits/level_edits.h"

namespace jasper::mode_edits
{

namespace
{

constexpr const char* kKey = "vehicle_classes";
constexpr const char* kSpeeds = "speeds";

const std::vector<std::string> kFields = {kWalk, kRun, kCanRun, kFirstAnimation, kPassable, kDismount, kTurnFrames,
                                          kBumps, kKeepsMoving};

/// A list of the world whose entries name movement modes, and the field that does.
struct User
{
   const char* key;
   const char* field;
};

constexpr std::array<User, 2> kUsers = {{{"behaviors", kPassable}, {"encounter_methods", "vehicles"}}};

json::Array given(const json::Object& world)
{
   return world.array(kKey) != nullptr ? *world.array(kKey) : json::Array{VehicleClass::kOnFoot};
}

/// The world's modes, written out when it gives none.
json::Array& modes(json::Object& world)
{
   if (world.array(kKey) == nullptr)
   {
      world.set(kKey, given(world));
   }

   return *world.edit_array(kKey);
}

size_t position_of(const json::Object& world, const std::string& name)
{
   int index = index_of(names(world), name);

   if (index < 0)
   {
      throw DocumentError(message("no movement mode ", json::repr(name)));
   }

   return static_cast<size_t>(index);
}

/// Checks the name of a new or renamed mode.
std::string free_name(const json::Object& world, const std::string& wanted)
{
   std::string name = trimmed(wanted);

   if (name.empty())
   {
      throw DocumentError("movement mode names can't be empty");
   }

   if (contains(names(world), name))
   {
      throw DocumentError(message("there is already a movement mode ", json::repr(name)));
   }

   return name;
}

/// Renames a mode in the behaviors and encounter methods, or takes it out of them.
void follow(json::Object& world, const std::string& old_name, const std::optional<std::string>& new_name)
{
   for (const User& user : kUsers)
   {
      json::Array* users = world.edit_array(user.key);

      for (size_t i = 0; users != nullptr && i < users->size(); i++)
      {
         json::Object* one = users->edit(i).edit_object();
         json::Array* listed = one != nullptr ? one->edit_array(user.field) : nullptr;

         if (listed != nullptr && new_name)
         {
            std::ranges::replace(listed->edit_all(), json::Value(old_name), json::Value(*new_name));
         }
         else if (listed != nullptr)
         {
            std::erase(listed->edit_all(), json::Value(old_name));
         }
      }
   }
}

bool flag_of(const json::Object& mode, const char* key, bool missing)
{
   const bool* flag = mode.get(key).flag();
   return flag != nullptr ? *flag : missing;
}

} // namespace

std::vector<std::string> names(const json::Object& world)
{
   std::vector<std::string> found;

   for (const json::Value& mode : given(world))
   {
      bool is_named = mode.object() != nullptr && mode.object()->contains("name");
      found.push_back(json::words(is_named ? mode.object()->get("name") : mode));
   }

   return found;
}

std::vector<std::string> behaviors(const json::Object& world)
{
   std::vector<std::string> found;

   for (const json::Object* behavior : world.objects("behaviors"))
   {
      found.push_back(json::words(behavior->get("name")));
   }

   return found;
}

std::vector<Row> rows(const json::Object& world)
{
   std::vector<std::string> all = names(world);
   json::Array listed = given(world);
   std::vector<Row> made;

   for (size_t i = 0; i < all.size(); i++)
   {
      json::Object mode = listed[i].object() != nullptr ? *listed[i].object() : json::Object();
      json::Object speeds = mode.child(kSpeeds) != nullptr ? *mode.child(kSpeeds) : json::Object();

      Row row;
      row.name = all[i];
      row.walk = speeds.integer(kWalk, VehicleClass::kDefaultWalk);
      row.run = speeds.integer(kRun, VehicleClass::kDefaultRun);
      row.can_run = flag_of(mode, kCanRun, true);
      row.first_animation = mode.integer(kFirstAnimation, 0);
      row.dismounts = flag_of(mode, kDismount, false);
      row.turn_frames = mode.integer(kTurnFrames, 0);
      row.bumps = flag_of(mode, kBumps, false);
      row.keeps_moving = flag_of(mode, kKeepsMoving, false);

      if (mode.array(kPassable) != nullptr)
      {
         row.passable = mode.texts(kPassable);
      }

      for (const json::Object* behavior : world.objects("behaviors"))
      {
         std::string name = json::words(behavior->get("name"));
         bool lets_in = behavior->array(kPassable) == nullptr || contains(behavior->texts(kPassable), row.name);

         if (!behavior->get("solid").is_truthy() && lets_in && (!row.passable || contains(*row.passable, name)))
         {
            row.enters.push_back(name);
         }
      }

      made.push_back(std::move(row));
   }

   return made;
}

void add(json::Object& world, const std::string& wanted)
{
   std::string name = free_name(world, wanted);

   if (names(world).size() >= static_cast<size_t>(VehicleClass::kMaxClasses))
   {
      throw DocumentError(message("at most ", VehicleClass::kMaxClasses, " movement modes (the engine's limit)"));
   }

   level_edits::guarded(world, [&] { modes(world).add(name); });
}

void rename(json::Object& world, const std::string& old_name, const std::string& new_name)
{
   std::string name = free_name(world, new_name);

   level_edits::guarded(world, [&]
   {
      json::Value& mode = modes(world).edit(position_of(world, old_name));

      if (json::Object* fields = mode.edit_object())
      {
         fields->set("name", name);
      }
      else
      {
         mode = name;
      }

      follow(world, old_name, name);
   });
}

void remove(json::Object& world, const std::string& name)
{
   size_t position = position_of(world, name);

   if (position == 0)
   {
      throw DocumentError("class 0 is on foot: rename it instead");
   }

   level_edits::guarded(world, [&]
   {
      modes(world).remove_at(position);
      follow(world, name, std::nullopt);
   });
}

void move(json::Object& world, const std::string& name, int delta)
{
   int position = static_cast<int>(position_of(world, name));
   int target = position + delta;

   if (position > 0 && target > 0 && target < static_cast<int>(names(world).size()))
   {
      std::vector<json::Value>& all = modes(world).edit_all();
      json::Value moved = all[static_cast<size_t>(position)];
      all.erase(all.begin() + position);
      all.insert(all.begin() + target, std::move(moved));
   }
}

void set(json::Object& world, const std::string& name, const std::string& field, const json::Value& value)
{
   if (!contains(kFields, field))
   {
      throw DocumentError("a movement mode's fields are " + join(kFields, ", "));
   }

   if (field == kPassable && !value.is_null())
   {
      std::vector<std::string> known = behaviors(world);
      std::vector<std::string> unknown;

      for (const json::Value& entry : value.array() != nullptr ? *value.array() : json::Array{value})
      {
         if (value.array() == nullptr || !contains(known, json::words(entry)))
         {
            unknown.push_back(json::repr(entry));
         }
      }

      if (!unknown.empty())
      {
         throw DocumentError(message("passable lists behaviors (", join(known, ", "), "), got [", join(unknown, ", "),
                                     "]"));
      }
   }

   level_edits::guarded(world, [&]
   {
      int position = index_of(names(world), name);

      if (position < 0)
      {
         throw DocumentError(message("no movement mode ", json::repr(name), " (", join(names(world), ", "), ")"));
      }

      json::Value& entry = modes(world).edit(static_cast<size_t>(position));

      if (entry.object() == nullptr)
      {
         entry = json::Object{{"name", entry}};
      }

      json::Object& mode = *entry.edit_object();
      json::Object& holder = field == kWalk || field == kRun ? mode.child_or_new(kSpeeds) : mode;

      if (value.is_null())
      {
         holder.remove(field);
      }
      else
      {
         holder.set(field, value);
      }

      if (mode.child(kSpeeds) != nullptr && mode.child(kSpeeds)->empty())
      {
         mode.remove(kSpeeds);
      }
   });
}

std::vector<std::string> script_uses(const std::filesystem::path& world_file, const std::string& name)
{
   std::vector<std::string> uses;

   try
   {
      std::optional<std::filesystem::path> project = project_manifest::find(world_file);
      project_manifest::Files files = project ? project_manifest::files(json::load(*project), *project)
                                              : project_manifest::Files();
      auto scripts = files.find("scripts");

      if (scripts == files.end())
      {
         return uses;
      }

      const std::regex statement(R"(\bvehicle\s+([A-Za-z_][A-Za-z0-9_]*)\s*;)");

      for (const std::string& file : json::load(scripts->second).texts("sources"))
      {
         std::string text;

         try
         {
            text = read_text_file(scripts->second.parent_path() / file);
         }
         catch (const FileError&)
         {
            continue;
         }

         for (std::sregex_iterator found(text.begin(), text.end(), statement), end; found != end; ++found)
         {
            if ((*found)[1] == name)
            {
               auto line = std::count(text.begin(), text.begin() + found->position(), '\n') + 1;
               uses.push_back(message("scripts: ", file, " line ", static_cast<int64_t>(line)));
            }
         }
      }
   }
   catch (const StudioError&)
   {
      // A game whose manifests cannot be read has no scripts to warn about.
   }

   return uses;
}

} // namespace jasper::mode_edits
