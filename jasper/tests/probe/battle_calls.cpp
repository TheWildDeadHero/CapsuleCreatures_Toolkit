/// @file
/// The calls about a battle's rules: rulesets and effect logic.
#include "calls.h"
#include "collections.h"
#include "compilers/battles/battle_compiler.h"
#include "compilers/battles/battle_writer.h"
#include "compilers/effects/effect_bank.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_parser.h"
#include "compilers/effects/pure_writer.h"
#include "compilers/rulesets/ruleset_binder.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "compilers/rulesets/ruleset_writer.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper::probe
{

namespace
{

constexpr const char* kLogicFile = "test.ceffect";
constexpr const char* kPlace = "here";

const json::Object& child_or_none(const json::Object& request, std::string_view key)
{
   static const json::Object kNothing;
   return request.child(key) != nullptr ? *request.child(key) : kNothing;
}

} // namespace

json::Value compile_ruleset(const json::Object& request)
{
   Ruleset ruleset = ruleset_compiler::load(request.get("data"), kPlace);
   BoundRuleset bound = ruleset_binder::bind(ruleset, std::nullopt, kPlace);
   std::vector<std::string> lines = ruleset_writer::functions(ruleset, ruleset.stat_formulas.names());
   append(lines, ruleset_writer::pipelines(bound));
   return json::Array::of(lines);
}

json::Value run_pipeline(const json::Object& request)
{
   BoundRuleset bound =
      ruleset_binder::bind(ruleset_compiler::load(request.get("data"), kPlace), std::nullopt, kPlace);
   Values values;

   for (const auto& [name, value] : child_or_none(request, "values"))
   {
      values[name] = *value.integer();
   }

   int64_t added = request.integer("add", 0);
   PipelineRun run = ruleset_binder::run(
      bound, *request.text("name"), values,
      {.point = [&](const std::string&, int64_t value) -> std::optional<int64_t> { return value + added; },
       .roll = ruleset_binder::fixed_roll(request.integer("roll", 0))});
   json::Object found;

   for (const auto& [name, value] : run.variables)
   {
      found.set(name, value);
   }

   return found;
}

json::Value parse_logic(const json::Object& request)
{
   return effects::parse_tree(*request.text("text"), kLogicFile);
}

json::Value format_logic(const json::Object& request)
{
   return effects::format_logic(*effects::parse_tree(*request.text("text"), kLogicFile).object());
}

json::Value compile_logic(const json::Object& request)
{
   effects::Catalog catalog(child_or_none(request, "structure"));
   effects::ParsedLogic logic = effects::parse_logic(*request.text("text"), kLogicFile);
   const json::Array& owners = *logic.tree.object()->array("owners");
   effects::Compiler compiler = effects::Compiler::compile({owners.begin(), owners.end()}, catalog,
                                                           {.file = kLogicFile, .positions = &logic.positions});
   json::Value messages = json::Array::of(mapped(
      compiler.diagnostics(), [](const effects::Diagnostic& one) { return message(one.code, " ", one.text()); }));

   if (!compiler.errors().empty())
   {
      return json::Array{messages, nullptr, nullptr};
   }

   effects::Bank bank(compiler);
   return json::Array{messages, bank.describe(), effects::write_points(bank.points)};
}

json::Value run_point(const json::Object& request)
{
   effects::Catalog catalog(child_or_none(request, "structure"));
   effects::PureHandler function = effects::Compiler::point_function(*request.child("handler"), catalog);
   int64_t salt = request.integer("salt", 0);

   // A made-up battle, the same as in compare_effects.py.
   auto read = [salt](bool asks, int index, int subject, int argument)
   {
      int64_t number = salt * (index + 1) * 7919 + subject * 31 + argument * 17 + (asks ? 1 : 0);
      return number % 211 - 40;
   };
   return function.run(request.integer("value", 0), read);
}

json::Value compile_battle(const json::Object& request)
{
   static const auto kPage = std::make_shared<const CodePage>(
      engine_folder::default_page(*request.text("engine")));
   battles::BattleOptions options = {.page = kPage};

   for (const auto& [path, data] : child_or_none(request, "sources"))
   {
      options.sources.documents[path] = data;
   }

   if (const std::string* platform = request.text("platform"))
   {
      options.platform = *platform;
   }

   if (const std::string* scripts = request.text("scripts"))
   {
      options.scripts = *scripts;
   }

   std::shared_ptr<const battles::BattleInfo> battle = battles::battle_compiler::compile(*request.text("path"),
                                                                                         options);
   std::string ids = battles::battle_writer::write_ids(*battle);
   return json::Array{battles::battle_writer::write(*battle), ids};
}

} // namespace jasper::probe
