/// @file
/// The calls about texts and scripts. What comes from the battle and bestiary manifests is part of the request.
#include <algorithm>
#include <filesystem>
#include <memory>

#include "calls.h"
#include "errors.h"
#include "files.h"
#include "game_text/code_page.h"
#include "json/json_text.h"
#include "scripts/script_compiler.h"
#include "scripts/script_surroundings.h"
#include "shapes.h"
#include "text.h"

namespace jasper::probe
{

namespace
{

/// The script language of an engine; the one asked last is kept, as reading it anew for every request takes too long.
const ScriptLanguage& language_of(const std::string& engine)
{
   static std::string last;
   static std::unique_ptr<ScriptLanguage> language;

   if (!language || engine != last)
   {
      language = std::make_unique<ScriptLanguage>(ScriptMachine::of_engine(engine));
      last = engine;
   }

   return *language;
}

bool is_on(const json::Object& from, const char* key)
{
   const bool* flag = from.get(key).flag();
   return flag != nullptr && *flag;
}

std::optional<std::string> optional_text(const json::Object& from, const char* key)
{
   const std::string* text = from.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

int integer(const json::Object& from, const char* key)
{
   return static_cast<int>(from.integer(key, 0));
}

ScriptBattle read_battle(const json::Object& given)
{
   ScriptBattle battle;
   battle.has_layout = true;
   battle.party_size = integer(given, "party_size");
   battle.items = given.texts("items");
   battle.shops = given.texts("shops");
   battle.expressions = given.texts("expressions");
   battle.roles.clear();

   for (const json::Object* role : given.objects("roles"))
   {
      battle.roles.push_back({role->text_or("name", ""), integer(*role, "id"), integer(*role, "width"),
                              integer(*role, "count")});
   }

   for (const json::Object* effect : given.objects("field_effects"))
   {
      battle.field_effects.push_back({effect->text_or("name", ""), effect->text_or("label", ""),
                                      optional_text(*effect, "expiry"), integer(*effect, "unit_id"),
                                      integer(*effect, "stack_id"), integer(*effect, "flags")});
   }

   for (const json::Object* effect : given.objects("step_effects"))
   {
      std::vector<int> messages;

      for (const json::Value& id : *effect->array("message_ids"))
      {
         messages.push_back(static_cast<int>(*id.integer()));
      }

      battle.step_effects.push_back({effect->text_or("name", ""), effect->text_or("label", ""),
                                     integer(*effect, "every"), optional_text(*effect, "script"),
                                     integer(*effect, "damage_id"), messages});
   }

   for (const json::Object* action : given.objects("field_actions"))
   {
      const auto& targets = ScriptBattle::FieldAction::kTargets;
      auto target = std::find(targets.begin(), targets.end(), action->text_or("target", ""));
      battle.field_actions.push_back({action->text_or("name", ""), action->text_or("label", ""),
                                      static_cast<ScriptBattle::FieldAction::Target>(target - targets.begin()),
                                      action->text_or("target_name", ""), action->text_or("script", ""),
                                      optional_text(*action, "question"), action->text_or("requires", "")});
   }

   for (const json::Object* method : given.objects("combine_methods"))
   {
      std::vector<bool> are_items;

      for (const json::Value& record : *method->array("records"))
      {
         are_items.push_back(record.is_null());
      }

      battle.combine_methods.push_back({method->text_or("name", ""), integer(*method, "min"), integer(*method, "max"),
                                        is_on(*method, "offers"), is_on(*method, "from_boxes"), are_items});
   }

   const json::Object& eggs = child(given, "eggs");
   battle.eggs.has_eggs = is_on(eggs, "eggs");
   battle.eggs.nurseries = eggs.texts("nurseries");
   battle.eggs.hatch_script = optional_text(eggs, "hatch_script");
   const json::Object& calls = child(given, "calls");
   battle.calls.lists = calls.texts("lists");

   for (const json::Object* method : calls.objects("methods"))
   {
      battle.calls.methods.emplace_back(method->text_or("name", ""), is_on(*method, "incoming"));
   }

   for (const auto& [event, script] : child(calls, "scripts"))
   {
      if (script.text() != nullptr)
      {
         battle.calls.scripts[event] = *script.text();
      }
   }

   return battle;
}

ScriptBestiary read_bestiary(const json::Object& given)
{
   auto names = [&](const char* key)
   {
      ScriptBestiary::Names found;

      for (const auto& [name, id] : child(given, key))
      {
         found.emplace_back(name, static_cast<int>(id.integer() != nullptr ? *id.integer() : 0));
      }

      return found;
   };

   ScriptBestiary bestiary = {names("entries"), names("params"), names("functions"), names("areas"),
                              names("dexes"), given.texts("save_params"), {}};

   for (const auto& [name, id] : names("ids"))
   {
      bestiary.constants[name] = id;
   }

   return bestiary;
}

json::Object shown_bank(const ScriptBank& bank, const ScriptCompiler& made)
{
   json::Object shown;
   auto identity = [](const auto& record) { return row(record); };
   shown.set("code", row(bank.code));
   shown.set("scripts",
             rows(bank.scripts, [](const auto& s) { return json::Array{s.offset, s.length, s.waits ? 1 : 0}; }));
   shown.set("names", rows(bank.scripts, [](const auto& s) { return s.name; }));
   shown.set("text", row(bank.texts));
   shown.set("flag_first", row(bank.first_flags));
   shown.set("flag_bytes", row(bank.flag_bytes));
   shown.set("var_bytes", row(bank.variable_bytes));
   shown.set("vars", rows(bank.variables, [](const auto& v)
   {
      return json::Array{v.lowest, v.highest, v.offset, v.lifetime, v.bytes};
   }));
   shown.set("maps", rows(bank.maps, [](const auto& m)
   {
      return json::Array{int64_t{m.key}, m.first_trigger, m.trigger_count, m.name};
   }));
   shown.set("triggers", rows(bank.triggers, [](const auto& t)
   {
      return json::Array{t.script, t.condition, t.first_dependency, t.dependency_count, t.kind};
   }));
   shown.set("deps", row(bank.dependencies));
   shown.set("flag_names", json::Array::of(bank.flags));
   shown.set("var_names", rows(bank.variables, [](const auto& v) { return v.name; }));
   shown.set("natives", json::Array::of(bank.natives));
   shown.set("script_count", bank.script_count);
   shown.set("uses_self", json::Array::of({bank.self_switch_users.begin(), bank.self_switch_users.end()}));
   shown.set("placeholders", rows(bank.placeholders, [](const auto& p)
   {
      return json::Array{p.kind, p.slot, p.id, p.text};
   }));
   shown.set("name_bytes", bank.name_bytes);
   shown.set("field_effects", rows(bank.field_effects, identity));
   shown.set("step_effects", rows(bank.step_effects, identity));
   shown.set("field_actions", rows(bank.field_actions, identity));
   shown.set("refs", rows(bank.requirements, [](const auto& r)
   {
      return json::Array{r.second, r.first.kind == ScriptName::Kind::Flag ? 0 : 1};
   }));
   shown.set("flight_points", rows(bank.flight_points, identity));
   shown.set("hatch", bank.hatch ? json::Value(row(*bank.hatch)) : json::Value());
   shown.set("calls", bank.calls ? json::Value(row(*bank.calls)) : json::Value());
   shown.set("save_bytes", made.save_bytes());
   json::Array counts;

   for (const auto& [name, count] : made.operation_counts())
   {
      if (count > 0)
      {
         counts.add(json::Array{name, count});
      }
   }

   shown.set("counts", counts);
   return shown;
}

} // namespace

json::Value describe_page(const json::Object& request)
{
   CodePage page(child(request, "page"), "page");
   auto [first, count] = page.font_span();
   return json::Array{row(page.glyph_codes()), row(page.named_codes()), json::Array{first, count}};
}

json::Value encode_text(const json::Object& request)
{
   CodePage page(child(request, "page"), "page");
   text_format::Arguments field = text_format::field_placeholders(request.texts("field"));
   TextMarkup markup = request.get("field").is_null() ? TextMarkup() : TextMarkup::field(field);
   markup.terms = child(request, "terms");

   for (const std::string& name : request.texts("placeholders"))
   {
      markup.placeholders.insert(name);
   }

   const bool* has_markup = request.get("markup").flag();
   bool is_plain = has_markup != nullptr && !*has_markup;
   CodePage::Codes codes = page.encode(request.get("text"), "text", is_plain ? std::nullopt : std::optional(markup));
   return json::Array{row(codes), page.decode(codes, field),
                      json::Array::of(page.missing(request.text_or("text", "")))};
}

json::Value parse_script(const json::Object& request)
{
   std::string engine = request.text_or("engine", "");
   const ScriptLanguage& language = language_of(engine);
   json::Array items;

   for (const ScriptNode& item : ScriptParser(request.text_or("source", ""), "x.cscript", language).declarations())
   {
      items.add(item);
   }

   return items;
}

json::Value compile_scripts(const json::Object& request)
{
   ScriptCompiler::Inputs inputs = {
      [&](const std::string& path)
      {
         const std::string* text = child(request, "sources").text(path);

         if (text == nullptr)
         {
            throw FileError("cannot read " + path + ": ");
         }

         return *text;
      },
      std::make_shared<const CodePage>(child(request, "page"), "page")};

   if (const json::Object* assets = request.child("assets"))
   {
      inputs.assets.emplace();

      for (const auto& [key, kind] : *assets)
      {
         (*inputs.assets)[static_cast<uint32_t>(std::stoul(key))] = *kind.text();
      }
   }

   if (const std::string* path = request.text("world"))
   {
      std::filesystem::path folder = std::filesystem::path(*path).parent_path();
      inputs.world = ScriptWorld::read(json::load(*path), [&](const std::string& map) -> std::optional<json::Object>
      {
         try
         {
            return json::load(folder / map);
         }
         catch (const StudioError&)
         {
            return std::nullopt;
         }
      });
   }

   if (const json::Object* battle = request.child("battle"))
   {
      inputs.battle = [battle] { return read_battle(*battle); };
   }

   if (const json::Object* bestiary = request.child("bestiary"))
   {
      inputs.bestiary = [bestiary] { return read_bestiary(*bestiary); };
   }

   ScriptCompiler made(child(request, "manifest"), language_of(request.text_or("engine", "")), std::move(inputs));
   json::Array diagnostics = rows(made.diagnostics(), [](const ScriptDiagnostic& d)
   {
      return json::Array{d.is_error ? "error" : "warning", d.reason, d.place.file, d.place.line, d.place.column};
   });
   bool has_bank = !made.has_errors() && made.bank();
   return json::Array{diagnostics, has_bank ? json::Value(shown_bank(*made.bank(), made)) : json::Value()};
}

json::Value compile_game(const json::Object& request)
{
   std::filesystem::path path = request.text_or("path", "");
   json::Object manifest = json::load(path);
   ScriptSurroundings surroundings(manifest, path, request.text_or("engine", ""));
   ScriptOutline::Texts sources;

   for (const std::string& name : manifest.texts("sources"))
   {
      if (const std::string* given = child(request, "sources").text(name))
      {
         sources[name] = *given;
      }
      else if (std::filesystem::path file = path.parent_path() / name; is_there(file))
      {
         sources[name] = read_text_file(file);
      }
   }

   std::unique_ptr<const ScriptCompiler> made = surroundings.compile(manifest, sources);
   json::Array messages = rows(made->diagnostics(), [](const ScriptDiagnostic& d)
   {
      std::string place = d.place.line > 0 ? message(":", d.place.line, ":", d.place.column) : "";
      return message(d.place.file.empty() ? "manifest" : d.place.file, place, ": ", d.is_error ? "error" : "warning",
                     ": ", d.reason);
   });
   bool has_bank = !made->has_errors() && made->bank();
   return json::Object{{"messages", messages},
                       {"result", has_bank ? json::Value(shown_bank(*made->bank(), *made)) : json::Value()}};
}

json::Value compile_outcome(const json::Object& request)
{
   json::Value made = compile_game(request);
   json::Value bank = made.object()->get("result");

   if (bank.is_null())
   {
      throw DocumentError("the scripts have errors");
   }

   return bank;
}

} // namespace jasper::probe
