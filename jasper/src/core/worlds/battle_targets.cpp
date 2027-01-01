/// @file
/// See battle_targets.h.
#include "worlds/battle_targets.h"

#include <algorithm>
#include <memory>

#include "compilers/battle_manifest.h"
#include "documents/document.h"
#include "errors.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"

namespace jasper::battle_targets
{

namespace
{

constexpr const char* kActions = "field_actions";
constexpr const char* kTarget = "target";

/// A file's document when a page has it open, or one of its own.
std::shared_ptr<Document> shared(const std::filesystem::path& path, std::string_view schema, const Workspace* open)
{
   std::shared_ptr<Document> found = open != nullptr ? open->find(path) : nullptr;
   return found ? found : Document::open(path, schema);
}

/// The manifest that holds the field actions of the game a world belongs to, or null when it has none.
std::shared_ptr<Document> open_manifest(const std::filesystem::path& world, const Workspace* open)
{
   std::optional<std::filesystem::path> project = project_manifest::find(world);

   if (!project)
   {
      return nullptr;
   }

   try
   {
      project_manifest::Files files = project_manifest::files(json::load(*project), *project);
      auto battle = files.find("battle");

      if (battle == files.end())
      {
         return nullptr;
      }

      std::shared_ptr<Document> content = shared(battle->second, battle_manifest::kSchema, open);
      const std::string* named = content->data().text(battle_manifest::kStructureKey);

      if (named == nullptr)
      {
         return nullptr;
      }

      std::shared_ptr<Document> structure =
         shared(content->path().parent_path() / *named, battle_manifest::kStructureSchema, open);
      return content->data().contains(kActions) ? content : structure;
   }
   catch (const StudioError&)
   {
      // Battle data that cannot be read has no field actions to follow; the Battle page says what is wrong with it.
      return nullptr;
   }
}

bool does_target(const json::Object& action, const List& list, const std::string& name)
{
   const json::Object* target = action.child(kTarget);
   return target != nullptr && target->get(list.target).is(name);
}

std::string shown(const json::Object& action)
{
   return message("field action ", json::words(action.get("name")));
}

/// Writes one rename.
void follow_one(const std::filesystem::path& world, const Workspace* open, const List& list,
                const std::string& old_name, const std::string& name, std::vector<std::string>& followed)
{
   std::shared_ptr<Document> manifest = open_manifest(world, open);

   if (!manifest)
   {
      return;
   }

   size_t known = followed.size();
   bool was_unsaved = manifest->dirty();

   manifest->edit("Follow the world's rename", [&]
   {
      json::Array* actions = manifest->edit_data().edit_array(kActions);

      for (size_t i = 0; actions != nullptr && i < actions->size(); i++)
      {
         const json::Object* action = (*actions)[i].object();

         if (action != nullptr && does_target(*action, list, old_name))
         {
            followed.push_back(message(shown(*action), ": ", old_name, " -> ", name));
            actions->edit(i).edit_object()->edit_child(kTarget)->set(list.target, name);
         }
      }
   });

   // The Battle page's own unsaved changes are saved with it.
   if (followed.size() > known && !was_unsaved)
   {
      manifest->save();
   }
}

} // namespace

std::vector<std::string> users_of(const std::filesystem::path& world, const Workspace* open, std::string_view key,
                                  const std::string& name)
{
   auto list = std::ranges::find(kLists, key, &List::key);
   std::shared_ptr<Document> manifest = list != kLists.end() ? open_manifest(world, open) : nullptr;
   std::vector<std::string> users;

   if (manifest)
   {
      for (const json::Object* action : manifest->data().objects(kActions))
      {
         if (does_target(*action, *list, name))
         {
            users.push_back(shown(*action));
         }
      }
   }

   return users;
}

Names saved_names(const std::filesystem::path& world)
{
   Names names;

   try
   {
      json::Object data = json::load(world);
      std::ranges::transform(kLists, names.begin(), [&](const List& list) { return data.texts(list.key); });
   }
   catch (const StudioError&)
   {
      // A world that was never saved has no names on disk.
   }

   return names;
}

std::vector<std::string> follow(const std::filesystem::path& world, const Workspace* open, const Names& before,
                                const Names& after)
{
   std::vector<std::string> followed;

   for (size_t list = 0; list < kLists.size(); list++)
   {
      const std::vector<std::string>& old_names = before[list];
      const std::vector<std::string>& names = after[list];

      for (size_t i = 0; old_names.size() == names.size() && i < names.size(); i++)
      {
         if (!contains(names, old_names[i]) && !contains(old_names, names[i]))
         {
            follow_one(world, open, kLists[list], old_names[i], names[i], followed);
         }
      }
   }

   return followed;
}

} // namespace jasper::battle_targets
