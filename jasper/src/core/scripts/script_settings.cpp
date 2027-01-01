/// @file
/// See script_settings.h.
#include "scripts/script_settings.h"

#include <algorithm>
#include <cstdint>
#include <set>

#include "compilers/manifests.h"
#include "game_text/text_format.h"
#include "json/json_text.h"
#include "scripts/script_error.h"
#include "text.h"

namespace jasper
{

namespace
{

const manifests::Keys kKeys = {
   "schema",      "sources",     "game",     "games",      "stack_depth", "assets", "world",      "placeholders",
   "terms",       "battle",      "save_history", "object_base", "warn_unused", "glitches", "vm",  "name_kinds",
   "counters",    "stats",       "stats_port", "bestiary",  "editor",      "record_layout",
};
const manifests::Keys kCounterKeys = {"var", "label"};
const manifests::Keys kStatKeys = {"var", "max"};
constexpr const char* kDefaultGame = "base";
constexpr int kDefaultStackDepth = 20;

bool has_only(const json::Object& fields, const manifests::Keys& allowed)
{
   return std::all_of(fields.begin(), fields.end(),
                      [&](const json::Object::Entry& entry) { return allowed.contains(entry.first); });
}

/// Refuses more entries than an engine constant allows.
void check_count(const char* what, size_t count, int most)
{
   if (count > static_cast<size_t>(most))
   {
      throw ScriptError(message(what, ": at most ", most));
   }
}

std::vector<std::string> read_name_kinds(const json::Value& value, const ScriptMachine& machine)
{
   auto is_kind = [](const json::Value& name) { return name.text() != nullptr && text_format::is_name(*name.text()); };

   if (value.array() == nullptr || !std::all_of(value.array()->begin(), value.array()->end(), is_kind))
   {
      throw ScriptError("name_kinds must be a list of lower-case names");
   }

   std::vector<std::string> names = value.array()->texts();
   std::vector<std::string> own = machine.words("NameKind");
   bool has_own = std::any_of(names.begin(), names.end(), [&](const std::string& name) { return contains(own, name); });

   if (has_own || distinct(names).size() != names.size())
   {
      throw ScriptError(message("name_kinds: each kind once, none of the engine's (", join(own, ", "), ")"));
   }

   check_count("name_kinds", names.size(), machine.constant("kMaxGameNameKinds"));
   return names;
}

std::vector<ScriptSettings::Counter> read_counters(const json::Value& value, const ScriptMachine& machine)
{
   if (value.object() == nullptr)
   {
      throw ScriptError("counters must be an object of name -> {\"var\": ..., \"label\": ...}");
   }

   std::vector<ScriptSettings::Counter> counters;

   for (const auto& [name, given] : *value.object())
   {
      const json::Object* fields = given.object();
      json::Value label = fields != nullptr ? fields->get("label", name) : json::Value();

      if (!text_format::is_name(name) || fields == nullptr || fields->text("var") == nullptr ||
          label.text() == nullptr || !has_only(*fields, kCounterKeys))
      {
         throw ScriptError(message("counters: ", json::repr(name),
                                   " needs a lower-case name and {\"var\": NAME} (and an optional label)"));
      }

      counters.push_back({name, *fields->text("var"), *label.text()});
   }

   check_count("counters", counters.size(), machine.constant("kMaxCounters"));
   return counters;
}

std::vector<ScriptSettings::Stat> read_stats(const json::Value& value, const json::Value& port,
                                             const ScriptMachine& machine)
{
   if (value.object() == nullptr)
   {
      throw ScriptError("stats must be an object of name -> {\"var\": ...}, {\"max\": ...} or {}");
   }

   if (port.flag() == nullptr)
   {
      throw ScriptError("stats_port must be true or false");
   }

   constexpr int64_t kHighest = UINT32_MAX;
   std::vector<ScriptSettings::Stat> stats;

   for (const auto& [name, given] : *value.object())
   {
      const json::Object* fields = given.object();

      if (!text_format::is_name(name) || fields == nullptr || !has_only(*fields, kStatKeys) ||
          fields->get("var", "").text() == nullptr)
      {
         throw ScriptError(message("stats: ", json::repr(name),
                                   " needs a lower-case name and {\"var\": NAME}, {\"max\": N} or {}"));
      }

      const int64_t* most = fields->get("max").integer();
      bool is_valid = most != nullptr && *most >= 1 && *most <= kHighest && !fields->contains("var");

      if (fields->contains("max") && !is_valid)
      {
         throw ScriptError(message("stats: ", json::repr(name), "'s max must be 1 to ", kHighest,
                                   " on a stat without a variable (a variable keeps its own range)"));
      }

      const std::string* variable = fields->text("var");
      stats.push_back({name, variable != nullptr ? std::optional(*variable) : std::nullopt});
   }

   check_count("stats", stats.size(), machine.constant("kMaxStats"));
   return stats;
}

} // namespace

const std::vector<ScriptSettings::MachineSwitch>& ScriptSettings::machine_switches()
{
   static const std::vector<MachineSwitch> kSwitches = {
      {"resume", {{"same_frame", 0}, {"next_frame", 1}}},
      {"random", {{"scaled", 0}, {"modulo", 2}}},
      {"vars", {{"saturate", 0}, {"wrap", 4}}},
   };
   return kSwitches;
}

int ScriptSettings::read_machine_flags(const json::Value& value)
{
   std::vector<std::string> names;

   for (const MachineSwitch& known : machine_switches())
   {
      names.push_back(known.name);
   }

   if (value.object() == nullptr)
   {
      throw ScriptError(message("vm must be an object (", join(names, ", "), ")"));
   }

   int bits = 0;

   for (const auto& [key, given] : *value.object())
   {
      int index = index_of(names, key);

      if (index < 0)
      {
         throw ScriptError(message("unknown vm key ", json::repr(key), " (", join(names, ", "), ")"));
      }

      const auto& values = machine_switches()[static_cast<size_t>(index)].values;
      auto found = std::find_if(values.begin(), values.end(), [&](const auto& entry) { return given.is(entry.first); });

      if (found == values.end())
      {
         std::vector<std::string> words;
         std::transform(values.begin(), values.end(), std::back_inserter(words), [](const auto& e) { return e.first; });
         throw ScriptError(message("vm ", key, " must be ", join(words, " or ")));
      }

      bits |= found->second;
   }

   return bits;
}

ScriptSettings ScriptSettings::read(const json::Object& manifest, const ScriptMachine& machine)
{
   ScriptSettings settings;

   for (const auto& [key, value] : manifest)
   {
      if (!kKeys.contains(key))
      {
         throw ScriptError("unknown manifest key " + json::repr(key));
      }
   }

   if (!manifest.get("schema").is(kSchema))
   {
      throw ScriptError(message("schema must be '", kSchema, "'"));
   }

   json::Value sources = manifest.get("sources", json::Array());

   if (sources.array() == nullptr || sources.array()->texts().size() != sources.array()->size())
   {
      throw ScriptError("sources must be a list of file paths");
   }

   settings.sources = sources.array()->texts();
   settings.game = manifest.get("game", kDefaultGame);

   if (const json::Array* games = manifest.array("games"))
   {
      settings.games = *games;
   }

   bool is_listed = settings.games && std::find(settings.games->begin(), settings.games->end(), settings.game) !=
                                         settings.games->end();

   if (!manifest.get("games").is_null() && !is_listed)
   {
      throw ScriptError(message("game ", json::repr(settings.game), " is not in games"));
   }

   json::Value depth = manifest.get("stack_depth", kDefaultStackDepth);
   int deepest = machine.constant("kMaxStack");

   // The engine takes true for 1 here.
   if (depth.flag() != nullptr && *depth.flag())
   {
      depth = 1;
   }

   if (depth.integer() == nullptr || *depth.integer() < 1 || *depth.integer() > deepest)
   {
      throw ScriptError(message("stack_depth must be 1-", deepest));
   }

   settings.stack_depth = static_cast<int>(*depth.integer());
   json::Value base = manifest.get("object_base", 0);

   if (base.integer() == nullptr || *base.integer() < 0 || *base.integer() > kMaxObjectBase)
   {
      throw ScriptError(message("object_base must be 0-", kMaxObjectBase));
   }

   settings.object_base = static_cast<int>(*base.integer());
   settings.name_kinds = read_name_kinds(manifest.get("name_kinds", json::Array()), machine);
   settings.counters = read_counters(manifest.get("counters", json::Object()), machine);
   settings.stats = read_stats(manifest.get("stats", json::Object()), manifest.get("stats_port", false), machine);
   settings.machine_flags = read_machine_flags(manifest.get("vm", json::Object()));
   json::Value warns = manifest.get("warn_unused", true);

   if (warns.flag() == nullptr)
   {
      throw ScriptError("warn_unused must be true or false");
   }

   settings.warns_unused = *warns.flag();
   json::Value glitches = manifest.get("glitches", json::Object());
   auto is_flag = [](const json::Object::Entry& entry) { return entry.second.flag() != nullptr; };

   if (glitches.object() == nullptr || !std::all_of(glitches.object()->begin(), glitches.object()->end(), is_flag))
   {
      throw ScriptError("glitches must map each glitch id to true (on) or false (off)");
   }

   for (const auto& [glitch, is_on] : *glitches.object())
   {
      settings.glitches[glitch] = *is_on.flag();
   }

   return settings;
}

} // namespace jasper
