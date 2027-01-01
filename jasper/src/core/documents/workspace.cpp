/// @file
/// See workspace.h.
#include "documents/workspace.h"

#include "errors.h"
#include "text.h"

namespace jasper
{

std::shared_ptr<Document> Workspace::find(const std::filesystem::path& path) const
{
   auto found = open_.find(real_path(path));
   return found != open_.end() ? found->second : nullptr;
}

std::shared_ptr<Document> Workspace::open(const std::filesystem::path& path, std::string_view schema,
                                          const Opener& opener)
{
   prune();
   std::filesystem::path full = real_path(path);

   if (std::shared_ptr<Document> known = find(full))
   {
      if (known->schema() != schema)
      {
         throw DocumentError(message(full.string(), " is open as ", known->schema(), ", not ", schema));
      }

      return known;
   }

   std::shared_ptr<Document> made = opener != nullptr ? opener(full, schema) : Document::open(full, schema);
   open_[full] = made;
   return made;
}

std::shared_ptr<Document> Workspace::adopt(std::shared_ptr<Document> document)
{
   return open_.try_emplace(real_path(document->path()), document).first->second;
}

void Workspace::forget(const Document& document)
{
   if (find(document.path()).get() == &document)
   {
      open_.erase(real_path(document.path()));
   }
}

std::vector<std::shared_ptr<Document>> Workspace::documents() const
{
   std::vector<std::shared_ptr<Document>> found;

   for (const auto& [path, document] : open_)
   {
      found.push_back(document);
   }

   return found;
}

std::vector<std::shared_ptr<Document>> Workspace::unsaved() const
{
   std::vector<std::shared_ptr<Document>> found = documents();
   std::erase_if(found, [](const std::shared_ptr<Document>& one) { return !one->dirty(); });
   return found;
}

UnsavedFiles::Texts Workspace::unsaved_texts() const
{
   UnsavedFiles::Texts texts;

   for (const std::shared_ptr<Document>& one : unsaved())
   {
      texts[one->path()] = one->file_text();
   }

   return texts;
}

void Workspace::prune()
{
   std::erase_if(open_, [](const auto& entry) { return entry.second.use_count() == 1 && !entry.second->dirty(); });
}

} // namespace jasper
