/// @file
/// The open game's documents, shared by the pages that edit them.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <string_view>
#include <vector>

#include "documents/document.h"
#include "files.h"

namespace jasper
{

/// One document for each file, whichever page opens it first, with one undo history and one unsaved mark. Who uses a
/// document keeps its pointer; one that nobody else keeps leaves, unless it has unsaved changes.
class Workspace
{
public:
   using Opener = std::function<std::unique_ptr<Document>(const std::filesystem::path&, std::string_view)>;

   /// A file's document when it is open, or null.
   std::shared_ptr<Document> find(const std::filesystem::path& path) const;

   /// A file's document, opened when it isn't yet. Throws DocumentError when it is open with another schema.
   /// @param opener  opens it in another way than Document::open()
   std::shared_ptr<Document> open(const std::filesystem::path& path, std::string_view schema,
                                  const Opener& opener = {});

   /// Shares a document made by its user (a new file); the one already open for the file wins.
   /// @return the document to go on with
   std::shared_ptr<Document> adopt(std::shared_ptr<Document> document);

   /// Takes a document out, whatever is unsaved in it: its file no longer belongs to the game.
   void forget(const Document& document);

   std::vector<std::shared_ptr<Document>> documents() const;
   std::vector<std::shared_ptr<Document>> unsaved() const;

   /// What the files with unsaved changes would hold, for compilers that read the files a manifest names.
   UnsavedFiles::Texts unsaved_texts() const;

private:
   void prune();

   std::map<std::filesystem::path, std::shared_ptr<Document>> open_;   ///< By their real paths.
};

} // namespace jasper
