/// @file
/// See bestiary_uses.h.
#include "bestiaries/bestiary_uses.h"

#include "battles/entry_tools.h"
#include "collections.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"

namespace jasper::bestiary_uses
{

namespace
{

using battle_edits::edit_objects;

constexpr const char* kSpecies = "species";
constexpr const char* kMove = "move";
constexpr const char* kName = "name";

/// The data of a file, as it is open or saved.
json::Object data_of(const std::filesystem::path& path, const Workspace& open)
{
   std::shared_ptr<Document> document = open.find(path);
   return document ? document->data() : json::load(path);
}

/// The battle a world names, or nothing.
std::optional<std::filesystem::path> battle_of(const std::filesystem::path& world, const Workspace& open)
{
   try
   {
      json::Object data = data_of(world, open);
      const std::string* relative = data.text("battle");
      return relative != nullptr ? std::optional(real_path(world.parent_path() / *relative)) : std::nullopt;
   }
   catch (const std::exception&)
   {
      return std::nullopt;
   }
}

/// Follows a species through the values of a bestiary.
class SpeciesWalker
{
public:
   SpeciesWalker(std::string where, std::string species, NewName name)
      : where_(std::move(where)), species_(std::move(species)), name_(std::move(name))
   {
   }

   void look(json::Object& from, const std::string& key, const std::string& line)
   {
      const json::Value& value = from.get(key);
      bool is_listed = value.array() != nullptr && battle_edits::place_of(*value.array(), species_) >= 0;

      if (!value.is(species_) && !is_listed)
      {
         return;
      }

      found.push_back(where_ + ": " + line);

      if (!name_)
      {
         return;
      }

      if (!is_listed)
      {
         from.set(key, *name_);
         return;
      }

      for (json::Value& item : from.edit_array(key)->edit_all())
      {
         item = item.is(species_) ? json::Value(*name_) : item;
      }
   }

   std::vector<std::string> found;

private:
   std::string where_;
   std::string species_;
   NewName name_;
};

} // namespace

std::vector<std::string> parameters_of(const json::Object& data, const std::string& kind)
{
   std::vector<std::string> found;

   for (const json::Object* one : data.objects("parameters"))
   {
      const json::Value& own = one->get("kind");
      const std::string* name = one->text(kName);

      if (name != nullptr && (own.is(kind) || (own.is("list") && one->get("of").is(kind))))
      {
         found.push_back(*name);
      }
   }

   return found;
}

std::optional<std::filesystem::path> file_for(const std::filesystem::path& battle, const Workspace& open)
{
   std::filesystem::path full = real_path(battle);
   std::optional<std::filesystem::path> project = project_manifest::find(full);

   if (!project)
   {
      return std::nullopt;
   }

   try
   {
      project_manifest::Files files = project_manifest::files(data_of(*project, open), *project);
      std::optional<std::filesystem::path> used;

      if (files.contains("battle"))
      {
         used = files.at("battle");
      }
      else if (files.contains("maps"))
      {
         used = battle_of(files.at("maps"), open);
      }

      auto bestiary = files.find("bestiary");

      if (!used || real_path(*used) != full || bestiary == files.end())
      {
         return std::nullopt;
      }

      std::filesystem::path path = real_path(bestiary->second);
      return open.find(path) || is_there(path) ? std::optional(path) : std::nullopt;
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

std::vector<std::string> of_move(json::Object& data, const std::string& where, const std::string& move,
                                 const NewName& name)
{
   std::vector<std::string> found;

   for (json::Object* function : edit_objects(data, "functions"))
   {
      if (!function->get("kind").is("research"))
      {
         continue;
      }

      for (json::Object* task : edit_objects(*function, "tasks"))
      {
         if (task->get(kMove).is(move))
         {
            found.push_back(where + ": research task " + json::words(task->get(kName)));
            task->set(kMove, name.value_or(move));
         }
      }
   }

   return found;
}

std::vector<std::string> of_species(json::Object& data, const std::string& where, const std::string& species,
                                    const NewName& name)
{
   SpeciesWalker walker(where, species, name);

   for (json::Object* entry : edit_objects(data, "entries"))
   {
      if (entry->get(kSpecies).is(species))
      {
         walker.look(*entry, kSpecies, "entry " + json::words(entry->get("key")));
      }
   }

   std::vector<std::string> naming = parameters_of(data, kSpecies);

   for (json::Object* parameter : edit_objects(data, "parameters"))
   {
      std::string own = parameter->text_or(kName, "");

      if (contains(naming, own))
      {
         walker.look(*parameter, "default", "parameter " + own + " default");
      }
   }

   json::Object* values = data.edit_child("values");

   for (const std::string& key : values != nullptr ? values->keys() : std::vector<std::string>())
   {
      json::Object* own = values->edit_child(key);

      for (const std::string& parameter : own != nullptr ? naming : std::vector<std::string>())
      {
         walker.look(*own, parameter, key + " " + parameter);
      }
   }

   return walker.found;
}

} // namespace jasper::bestiary_uses
