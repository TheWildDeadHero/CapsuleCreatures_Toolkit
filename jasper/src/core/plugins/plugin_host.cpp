/// @file
/// See plugin_host.h.
#include "plugins/plugin_host.h"

#include "collections.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "programs/programs.h"
#include "temporary_folder.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr std::chrono::seconds kLimit{60};
constexpr const char* kScriptFile = "plugin_host.py";

} // namespace

const json::Value& PluginAnswer::required() const
{
   if (error)
   {
      throw DocumentError(*error);
   }

   return result;
}

PluginRequest::PluginRequest(PluginTools tools, const std::filesystem::path& project,
                             const std::vector<std::shared_ptr<Document>>& unsaved,
                             const std::vector<PluginCall>& calls) :
   tools_(std::move(tools)), count_(calls.size())
{
   json::Object sources;
   json::Array asked;

   for (const std::shared_ptr<Document>& document : unsaved)
   {
      if (!document->is_text())
      {
         sources.set(document->path().string(), document->data());
      }
   }

   for (const PluginCall& call : calls)
   {
      asked.add(json::Array{call.name, call.arguments});
   }

   std::optional<std::filesystem::path> editor = tools_.editor.sources();
   text_ = json::format_flat(json::Object{{"engine", tools_.engine.string()},
                                          {"editor", editor ? json::Value(editor->string()) : json::Value()},
                                          {"project", project.string()},
                                          {"sources", std::move(sources)},
                                          {"calls", std::move(asked)}});
}

std::vector<PluginAnswer> PluginRequest::run() const
{
   try
   {
      return ask();
   }
   catch (const StudioError& e)
   {
      return std::vector<PluginAnswer>(count_, PluginAnswer{.error = e.what()});
   }
}

std::vector<PluginAnswer> PluginRequest::ask() const
{
   // A folder of its own: Python looks for modules beside the script.
   TemporaryFolder folder("jasper-plugins");
   std::filesystem::path script = folder.path() / kScriptFile;
   write_text_file(script, kPluginHostScript);
   ProgramRun answered = programs::run({.command = tools_.editor.script(script), .input = text_}, kLimit);

   if (answered.exit_code != 0 || answered.output.empty())
   {
      std::vector<std::string> lines = lines_of(trimmed(answered.errors));
      std::string last = lines.empty() ? "" : lines.back();
      throw DocumentError(message("the plugins could not be asked: ",
                                  !last.empty() ? last : message("Python ended with code ", answered.exit_code,
                                                                 " without an answer")));
   }

   json::Value answers = json::parse(answered.output);

   if (answers.array() == nullptr || answers.array()->objects().size() != count_)
   {
      throw DocumentError("the plugins could not be asked: the answer is damaged");
   }

   return mapped(answers.array()->objects(), [](const json::Object* answer)
   {
      const std::string* error = answer->text("error");
      return PluginAnswer{answer->get("result"), error != nullptr ? std::optional(*error) : std::nullopt};
   });
}

} // namespace jasper
