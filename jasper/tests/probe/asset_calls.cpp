/// @file
/// The asset compiler, for compare_assets.py.
#include "calls.h"
#include "compilers/assets/asset_compiler.h"
#include "compilers/assets/asset_expansion.h"
#include "compilers/assets/asset_source.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"

namespace jasper::probe
{

namespace
{

json::Value number(size_t count)
{
   return static_cast<int64_t>(count);
}

json::Value describe_fit(const FitReport& fit)
{
   json::Array lines;

   for (const WideLine& line : fit.lines)
   {
      lines.add(json::Object{{"key", line.key}, {"line", number(line.line)}, {"width", line.width}, {"box", line.box},
                             {"with_placeholders", line.has_placeholders}});
   }

   return json::Object{{"checked", fit.checked}, {"over", fit.over}, {"with_placeholders", fit.with_placeholders},
                       {"lines", lines}};
}

} // namespace

table_texts::Writing read_writing(const json::Object& request)
{
   const std::string* page = request.text("page");
   const std::string* scripts = request.text("scripts");
   table_texts::Writing writing = {std::make_shared<const CodePage>(
      page != nullptr ? CodePage(json::load(*page), *page) : engine_folder::default_page(*request.text("engine")))};

   if (scripts != nullptr)
   {
      writing.field = FieldText::load(*scripts, writing.page);
   }

   return writing;
}

json::Value compile_assets(const json::Object& request)
{
   FilesRead read;
   assets::Options options = {read_writing(request), request.text_or("language", "")};
   options.files = &read;
   CompiledAssets compiled = assets::compile(*request.child("manifest"), *request.text("folder"), options);
   json::Array files;
   json::Array saved;

   for (const std::filesystem::path& file : read)
   {
      files.add(file.string());
   }

   for (const CompiledSprite& sprite : compiled.sprites)
   {
      saved.add(sprite.grid ? number(sprite.grid->saved) : json::Value());
   }

   return json::Object{{"source", asset_source::write("assets.json", compiled)}, {"fit", describe_fit(compiled.fit)},
                       {"files", files}, {"bytes", number(asset_source::graphics_bytes(compiled))}, {"saved", saved}};
}

json::Value expand_assets(const json::Object& request)
{
   asset_expansion::Expanded expanded = asset_expansion::expand(*request.child("manifest"), *request.text("folder"));
   json::Array keys;

   for (const TableText& text : expanded.texts)
   {
      keys.add(text.key);
   }

   return json::Array{expanded.manifest, keys};
}

} // namespace jasper::probe
