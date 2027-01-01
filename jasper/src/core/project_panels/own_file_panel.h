/// @file
/// What the tabs with a file of their own have in common: a manifest that the project names, or not.
#pragma once

#include <memory>
#include <optional>
#include <string>

#include "documents/workspace.h"
#include "project_panels/project_panel.h"

namespace jasper
{

class OwnFilePanel : public ProjectPanel
{
public:
   /// @param workspace  the files the pages share; must outlive this
   /// @param schema     the schema of the file
   OwnFilePanel(Document& project, Workspace& workspace, std::string_view schema);

   void appear() override;
   Document* own_document() override;

protected:
   /// The file the project names, or nothing; throws DocumentError when it names it wrongly.
   virtual std::optional<std::filesystem::path> named_file() const = 0;

   /// Opens the file the project names, unless it is open. Keeps what goes wrong for problem().
   void open_named();

   /// The open file, or null.
   Document* file() const;

   /// Why the named file is not open, or empty.
   const std::string& problem() const;

   /// Runs a change of the file as one undo step; a refusal is told.
   /// @return whether it went through
   bool change(const std::string& label, const std::function<void(json::Object&)>& work);

private:
   Workspace& workspace_;
   std::string schema_;
   std::shared_ptr<Document> file_;
   std::string problem_;
};

} // namespace jasper
