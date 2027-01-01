/// @file
/// See script_battle_reader.h.
#include "scripts/script_battle_reader.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battle_manifest.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battles/call_compiler.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/field_compiler.h"
#include "compilers/battles/method_records.h"
#include "compilers/battles/nursery_compiler.h"
#include "compilers/battles/record_layout.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "scripts/script_error.h"
#include "text.h"

namespace jasper::script_battle_reader
{

namespace
{

constexpr int kDefaultStats = 6;              ///< The stats of a battle that names none.
constexpr const char* kLayout = "monster_layout";
constexpr const char* kStats = "stats";
constexpr const char* kLayoutSchema = "capsule.record-layout/1";
constexpr const char* kMessages = "messages";

/// Runs a part, and says what it was when its data is wrong.
template <typename Part>
auto guarded(const Part& part, const std::string& what)
{
   try
   {
      return part();
   }
   catch (const ManifestError& error)
   {
      throw ScriptError(what + error.what());
   }
}

std::vector<std::string> names(const json::Object& battle, const char* key)
{
   return mapped(battle.objects(key), [](const json::Object* entry) { return entry->text_or("name", "None"); });
}

/// Takes the roles of a layout in place of the engine's.
void take_layout(ScriptBattle& made, const battles::RecordLayout& layout)
{
   made.roles.clear();

   for (const std::string& role : layout.roles)
   {
      battles::RoleShape shape = layout.find(role).value();
      made.roles.push_back({role, shape.id, shape.width, shape.count});
   }

   made.party_size = layout.party_size;
   made.has_layout = true;
}

void read_layout(ScriptBattle& made, const json::Object& battle, const std::string& where)
{
   const json::Array* stats = battle.array(kStats);
   take_layout(made, battles::layout_compiler::compile(
                        battle.get(kLayout), message(where, ": ", kLayout), battles::PlatformLimits::kUsual,
                        stats != nullptr ? static_cast<int>(stats->size()) : kDefaultStats));
}

bool is_text(const json::Value& value)
{
   return value.text() != nullptr;
}

/// Reads a record layout file.
/// @param shown  its path as messages say it
battles::RecordLayout read_layout_file(const std::filesystem::path& path, const std::string& shown)
{
   json::Value given;

   try
   {
      given = json::parse(read_text_file(path));
   }
   catch (const StudioError& e)
   {
      std::string problem = e.what();
      battles::refuse(problem.starts_with(shown) ? problem : message(shown, ": ", problem));
   }

   const json::Object& file = battles::check_keys(given, {"schema", "editor", kStats, kLayout}, shown);

   if (!file.get("schema").is(kLayoutSchema))
   {
      battles::refuse(shown, ": schema must be ", kLayoutSchema);
   }

   const json::Array* stats = file.array(kStats);
   int most = battles::PlatformLimits::kUsual.max_stats;

   if (stats == nullptr || stats->empty() || !std::ranges::all_of(*stats, is_text))
   {
      battles::refuse(shown, ": stats must list the stat names (the per-stat roles' elements)");
   }

   if (count_of(*stats) > most)
   {
      battles::refuse(shown, ": ", stats->size(), " stats, this platform's engine holds at most ", most);
   }

   return battles::layout_compiler::compile(file.get(kLayout), message(shown, ": ", kLayout),
                                            battles::PlatformLimits::kUsual, count_of(*stats), 0, false);
}

/// Reads a battle manifest with its structure.
json::Object read_battle(const std::filesystem::path& path, const std::string& shown)
{
   return guarded([&] { return battle_manifest::read(path, {}); },
                  message("cannot read battle manifest ", shown, ": "));
}

std::string structure_name(const json::Object& battle, const std::filesystem::path& path)
{
   return battle_manifest::structure_path(battle, path).filename().string();
}

std::vector<ScriptBattle::FieldEffect> read_field_effects(const json::Object& battle, const std::string& where)
{
   using namespace battles::field_compiler;
   return mapped(compile_effects(battle.get(kEffects), where), [](const battles::FieldEffect& one)
   {
      return ScriptBattle::FieldEffect{one.name, one.label, one.expiry, index_of(units(), one.unit),
                                       index_of(stacks(), one.stack), one.persists ? 1 : 0};
   });
}

std::vector<ScriptBattle::StepEffect> read_step_effects(const json::Object& battle, const std::string& where)
{
   using namespace battles::field_compiler;
   std::vector<std::string> messages = battles::battle_messages::declared_messages(
      battle.get(kMessages, json::Object()));
   std::vector<battles::StepEffect> effects = compile_steps(battle.get(kSteps), messages, where);
   std::vector<ScriptBattle::StepEffect> found;

   for (const battles::StepEffect& one : effects)
   {
      const json::Object& entry = *(*battle.array(kSteps))[found.size()].object();
      const json::Object* told = entry.child(kMessages);
      std::vector<int> ids = mapped(step_moments(), [&](const std::string& moment)
      {
         const std::string* key = told != nullptr ? told->text(moment) : nullptr;
         return key != nullptr ? index_of(messages, *key) : battles::kNone8;
      });
      found.push_back({one.name, one.label, one.every, one.script, index_of(damage_rules(), one.damage), ids});
   }

   return found;
}

std::vector<ScriptBattle::FieldAction> read_field_actions(const json::Object& battle, const std::string& where)
{
   using namespace battles::field_compiler;
   return mapped(read_actions(battle.get(kActions), where), [](const battles::FieldAction& one)
   {
      auto target = static_cast<ScriptBattle::FieldAction::Target>(std::max(0, index_of(targets(), one.target)));
      return ScriptBattle::FieldAction{one.name, one.label, target, one.target_name.value_or(""), one.script,
                                       one.asks ? std::optional(one.question()) : std::nullopt,
                                       one.requires_text.value_or("")};
   });
}

std::vector<ScriptBattle::CombineMethod> read_methods(const json::Object& battle, const std::string& where)
{
   int most = 0;

   for (const std::string& platform : battles::PlatformLimits::platforms())
   {
      most = std::max(most, battles::PlatformLimits::of(platform).max_combine_inputs);
   }

   return mapped(battles::method_records::read(battle.get(battles::CombineCompiler::kKey), most, where),
                 [](const battles::MethodRecord& one)
   {
      return ScriptBattle::CombineMethod
      {
         one.name, one.min, one.max, one.source.get("result_chooser").is("player"),
         one.source.get("from_boxes").flag() != nullptr && *one.source.get("from_boxes").flag(),
         mapped(one.places, [](const std::optional<int>& place) { return !place.has_value(); })};
   });
}

ScriptBattle::Eggs read_eggs(const json::Object& battle, const std::string& where)
{
   ScriptBattle::Eggs made;
   made.nurseries = mapped(battles::NurseryCompiler::sources(battle, where), &battles::NurseryCompiler::Source::name);

   if (const json::Object* eggs = battle.child(battles::NurseryCompiler::kEggs))
   {
      const std::string* script = eggs->text("hatch_script");
      made.has_eggs = true;
      made.hatch_script = script != nullptr ? std::optional(*script) : std::nullopt;
   }

   return made;
}

ScriptBattle::Calls read_calls(const json::Object& battle, const std::string& where)
{
   ScriptBattle::Calls made;

   if (std::optional<battles::CallSection> section = battles::CallCompiler::read(battle, where))
   {
      for (const json::Object& list : section->lists)
      {
         made.lists.push_back(list.text_or("name", ""));
      }

      for (const json::Object& method : section->methods)
      {
         made.methods.emplace_back(method.text_or("name", ""),
                                   method.get("direction").is(battles::CallCompiler::kIncoming));
      }

      for (const auto& [event, script] : section->scripts)
      {
         made.scripts[event] = *script.text();
      }
   }

   return made;
}

} // namespace

ScriptBattle read(const std::filesystem::path& path, const std::string& shown)
{
   json::Object battle = read_battle(path, shown);
   std::string where = structure_name(battle, path);
   std::string end = message(" of ", shown, ": ");
   ScriptBattle made;
   guarded([&] { read_layout(made, battle, where); }, "");
   made.items = names(battle, "items");
   made.shops = names(battle, "shops");
   made.field_effects = guarded([&] { return read_field_effects(battle, where); },
                                "cannot read the field effects" + end);
   made.field_actions = guarded([&] { return read_field_actions(battle, where); },
                                "cannot read the field actions" + end);
   made.combine_methods = guarded([&] { return read_methods(battle, where); },
                                  "cannot read the combination methods" + end);
   made.step_effects = guarded([&] { return read_step_effects(battle, where); },
                               "cannot read the step effects" + end);
   made.eggs = guarded([&] { return read_eggs(battle, where); }, "cannot read the eggs" + end);
   made.calls = guarded([&] { return read_calls(battle, where); }, "cannot read the calls" + end);
   made.expressions = battles::method_records::expression_texts(battle.get(battles::CombineCompiler::kKey));

   for (const std::vector<std::string>& more : {battles::NurseryCompiler::expression_texts(battle),
                                                battles::CallCompiler::expression_texts(battle)})
   {
      made.expressions.insert(made.expressions.end(), more.begin(), more.end());
   }

   return made;
}

ScriptBattle read_record(const json::Object& manifest, const std::filesystem::path& folder)
{
   ScriptBattle made;

   if (const std::string* named = manifest.text("battle"))
   {
      std::filesystem::path path = folder / *named;
      json::Object battle = read_battle(path, path.string());
      guarded([&] { read_layout(made, battle, structure_name(battle, path)); }, "");
   }
   else if (const std::string* file = manifest.text(ScriptBattle::kLayoutKey))
   {
      std::filesystem::path path = folder / *file;
      guarded([&] { take_layout(made, read_layout_file(path, path.string())); }, "");
   }

   return made;
}

} // namespace jasper::script_battle_reader
