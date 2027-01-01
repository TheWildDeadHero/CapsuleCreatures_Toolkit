/// @file
/// See asset_session.h.
#include "asset_panels/asset_session.h"

#include "compilers/assets/asset_compiler.h"
#include "compilers/assets/asset_expansion.h"
#include "compilers/assets/font_compiler.h"
#include "errors.h"
#include "files.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper
{

namespace
{

std::shared_ptr<Document> open_in(asset_tables::OpenTables& opened, Workspace& workspace,
                                  const std::filesystem::path& path, std::string_view schema,
                                  const Workspace::Opener& opening)
{
   std::filesystem::path full = real_path(path);
   auto found = opened.find(full);

   if (found == opened.end())
   {
      found = opened.emplace(full, workspace.open(full, schema, opening)).first;
   }

   return found->second;
}

} // namespace

AssetSession::AssetSession(const std::filesystem::path& manifest, std::shared_ptr<Workspace> workspace,
                           std::filesystem::path engine)
   : workspace_(std::move(workspace)), manifest_(workspace_->open(manifest, assets::kSchema)),
     engine_(std::move(engine))
{
}

Document& AssetSession::manifest() const
{
   return *manifest_;
}

const std::filesystem::path& AssetSession::engine() const
{
   return engine_;
}

std::filesystem::path AssetSession::folder() const
{
   return manifest_->path().parent_path();
}

std::vector<Document*> AssetSession::documents() const
{
   std::vector<Document*> found = {manifest_.get()};

   for (const asset_tables::OpenTables* opened : {&tables_, &fonts_, &others_})
   {
      for (const auto& [path, document] : *opened)
      {
         found.push_back(document.get());
      }
   }

   return found;
}

const asset_tables::OpenTables& AssetSession::tables() const
{
   return tables_;
}

std::shared_ptr<Document> AssetSession::table(const std::filesystem::path& path)
{
   return open_in(tables_, *workspace_, path, asset_expansion::kTableSchema, &Document::open_keeping_layout);
}

std::shared_ptr<Document> AssetSession::font_file(const std::filesystem::path& path)
{
   return open_in(fonts_, *workspace_, path, fonts::kSchema, &Document::open_keeping_layout);
}

std::shared_ptr<Document> AssetSession::other_file(const std::filesystem::path& path, std::string_view schema)
{
   return open_in(others_, *workspace_, path, schema, &Document::open);
}

void AssetSession::add_saved(const std::shared_ptr<Document>& document)
{
   if (!others_.emplace(real_path(document->path()), workspace_->adopt(document)).second)
   {
      throw DocumentError(message(document->path().filename().string(), " is open already"));
   }
}

void AssetSession::find_writing()
{
   if (writing_)
   {
      return;
   }

   writing_problem_.reset();

   try
   {
      writing_ = GameWriting::of_file(manifest_->path(), engine_);
   }
   catch (const StudioError& e)
   {
      writing_problem_ = e.what();
      writing_ = GameWriting({std::make_shared<const CodePage>(engine_folder::default_page(engine_))});
   }

   writing_->set_open_fonts(&fonts_);
}

GameWriting& AssetSession::writing()
{
   find_writing();
   return *writing_;
}

const std::optional<std::string>& AssetSession::writing_problem()
{
   find_writing();
   return writing_problem_;
}

const PageFont& AssetSession::page_font()
{
   if (!page_font_)
   {
      page_font_ = page_font_of(manifest_->path(), engine_);
   }

   return *page_font_;
}

AssetRules AssetSession::rules()
{
   return AssetRules::of(engine_, writing().shared_page());
}

void AssetSession::forget_writing()
{
   writing_.reset();
   page_font_.reset();
}

AssetChecker& AssetSession::checker()
{
   return checker_;
}

const AssetReport* AssetSession::report_of(const std::string& key) const
{
   return checker_.reports().find(key);
}

} // namespace jasper
