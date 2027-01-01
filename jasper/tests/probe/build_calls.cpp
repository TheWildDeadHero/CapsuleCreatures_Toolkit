/// @file
/// How a game is built, for the comparison with the Python editor.
#include "builds/build_plan.h"
#include "builds/command_text.h"
#include "calls.h"
#include "collections.h"
#include "json/value.h"

namespace jasper::probe
{

using namespace builds;

static json::Value shown(const std::optional<BuildStep>& step)
{
   if (!step)
   {
      return {};
   }

   std::vector<std::string> values = mapped(step->environment, [](const auto& entry) { return entry.second; });
   return json::Array{step->title, json::Array::of(step->command), step->folder.string(), json::Array::of(values),
                      command_text::join(step->command)};
}

json::Value build_command(const json::Object& request)
{
   return command_text::join(command_text::split(*request.text("text")));
}

json::Value build_plans(const json::Object& request)
{
   std::string engine = request.text_or("engine", "");
   json::Array plans;

   for (const BuildTarget& target : BuildTarget::all())
   {
      BuildPlan plan = BuildPlan::of(*request.text("path"), target, request.get("debug").is_truthy(), engine);
      json::Array steps;

      for (const BuildStep& step : plan.steps)
      {
         steps.add(shown(step));
      }

      const json::Array* given = request.array("starter");
      std::optional<Command> starter = given != nullptr ? std::optional(given->texts())
                                                        : build_tools::starter(target, engine);
      std::optional<std::filesystem::path> output = plan.output();
      plans.add(json::Array{target.title, plan.folder.string(), json::Array::of(plan.problems), steps,
                            output ? json::Value(output->string()) : json::Value(),
                            shown(starter ? std::optional(plan.start(*starter)) : std::nullopt)});
   }

   return plans;
}

} // namespace jasper::probe
