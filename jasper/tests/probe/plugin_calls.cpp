/// @file
/// Plugins and their data, for compare_plugins.py.
#include <algorithm>

#include "calls.h"
#include "collections.h"
#include "errors.h"
#include "json/json_text.h"
#include "plugins/calendar_version.h"
#include "plugins/plugin_data.h"
#include "plugins/plugin_host.h"
#include "plugins/plugin_manifest.h"

namespace jasper::probe
{

namespace
{

constexpr const char* kProjectSchema = "capsule.project/1";

json::Value or_null(const std::optional<std::string>& text)
{
   return text ? json::Value(*text) : json::Value();
}

std::optional<std::string> optional_text(const json::Value& value)
{
   return value.text() != nullptr ? std::optional(*value.text()) : std::nullopt;
}

std::optional<json::Object> optional_block(const json::Value& value)
{
   return value.object() != nullptr ? std::optional(*value.object()) : std::nullopt;
}

/// Runs one step on the plugins' data: its name, then its arguments.
json::Value take_step(PluginData& data, const json::Array& step)
{
   constexpr size_t kSecond = 2;
   constexpr size_t kThird = 3;
   constexpr size_t kFourth = 4;
   auto text = [&](size_t place) { return *step[place].text(); };
   std::string name = text(0);

   if (name == "targets")
   {
      json::Array found;

      for (const PluginRecord& record : data.targets(text(1)))
      {
         found.add(json::Array{record.name, record.path.string()});
      }

      return found;
   }

   if (name == "names")
   {
      return json::Array::of(data.names(text(1)));
   }

   if (name == "records")
   {
      return json::Array::of(data.records(text(1), text(kSecond)));
   }

   if (name == "get")
   {
      return data.get(text(1), text(kSecond), text(kThird));
   }

   if (name == "set")
   {
      data.set(text(1), {text(kSecond), text(kThird), optional_block(step[kFourth])});
      return true;
   }

   if (name == "apply")
   {
      return data.apply(text(1), data.changes_of(text(1), step[kSecond]), "Apply");
   }

   return json::Array::of(data.follow_rename(text(1), text(kSecond), optional_text(step[kThird]), "Rename"));
}

} // namespace

json::Value check_version(const json::Object& request)
{
   return calendar_version::satisfies(*request.text("version"), *request.text("requirement"));
}

json::Value read_plugin(const json::Object& request)
{
   PluginManifest manifest = PluginManifest::read(*request.text("folder"));
   return json::Array{manifest.folder.string(), manifest.id, manifest.version, manifest.api, or_null(manifest.studio),
                      json::Array::of(manifest.plugins), or_null(manifest.extension), or_null(manifest.connector),
                      manifest.title};
}

json::Value list_plugins(const json::Object& request)
{
   json::Array found;

   for (const GamePlugin& plugin : GamePlugin::all(*Document::open(*request.text("project"), kProjectSchema)))
   {
      found.add(json::Array{plugin.folder.string(), or_null(plugin.problem)});
   }

   return found;
}

json::Value check_block(const json::Object& request)
{
   ConnectorField schema(*request.child("schema"));
   const json::Value& value = request.get("value");
   json::Array paths;

   for (const ConnectorField::Path& path : schema.references(*request.text("kind")))
   {
      paths.add(json::Array::of(path));
   }

   return json::Array{json::Array::of(schema.check(value, *request.text("where"))),
                      value.object() != nullptr ? json::Value(schema.complete(*value.object())) : json::Value(),
                      schema.start(), std::move(paths)};
}

json::Value ask_plugins(const json::Object& request)
{
   std::filesystem::path project = *request.text("project");
   std::filesystem::path engine = *request.text("engine");
   std::vector<PluginCall> calls;
   json::Array answers;

   for (const json::Value& call : *request.array("calls"))
   {
      calls.push_back({*(*call.array())[0].text(), *(*call.array())[1].object()});
   }

   for (const PluginAnswer& answer : PluginRequest({engine, PythonEditor::find({project})}, project, {}, calls).run())
   {
      answers.add(json::Array{answer.result, or_null(answer.error)});
   }

   return answers;
}

json::Value edit_plugin_data(const json::Object& request)
{
   auto workspace = std::make_shared<Workspace>();
   std::shared_ptr<Document> project = workspace->open(*request.text("project"), kProjectSchema);
   PluginData data(project, workspace, mapped(request.objects("connectors"), [](const json::Object* described)
   {
      return Connector::of(*described);
   }));
   json::Array answers;

   for (const json::Value& step : *request.array("steps"))
   {
      try
      {
         answers.add(json::Array{take_step(data, *step.array()), nullptr});
      }
      catch (const DocumentError& e)
      {
         answers.add(json::Array{nullptr, e.what()});
      }
   }

   json::Object files;

   for (const std::shared_ptr<Document>& document : workspace->unsaved())
   {
      files.set(document->path().string(), json::Array{document->data(), or_null(document->undo_label())});
   }

   return json::Array{std::move(answers), std::move(files)};
}

} // namespace jasper::probe
