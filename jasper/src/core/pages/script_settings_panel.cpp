/// @file
/// See script_settings_panel.h.
#include "pages/script_settings_panel.h"

#include <map>

#include "compilers/manifests.h"
#include "files.h"
#include "pages/scripts_page.h"
#include "scripts/script_settings.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kDefaultDepth = 20;
constexpr int kMaxDepth = 32;

/// How the user sees a switch of the script machine.
struct SwitchText
{
   const char* label;
   const char* tip;
};

const std::map<std::string, SwitchText> kSwitches = {
   {"resume", {"After a wait", "same_frame: the instruction after a wait runs in the frame the wait ends; "
                               "next_frame: on the next frame, as the reference games do"}},
   {"random", {"random(n)", "scaled: (r * n) >> 16; modulo: r % n, drawn even for n = 0, as the reference games do"}},
   {"vars", {"Full-range u8 / u16", "saturate: variables stop at the ends of their range; wrap: a u8 0..255 or u16 "
                                    "0..65535 starts again from the other end"}},
};

std::optional<json::Value> text_or_nothing(const std::string& text)
{
   return text.empty() ? std::nullopt : std::optional<json::Value>(text);
}

/// The names between commas.
std::vector<std::string> names_in(const std::string& text)
{
   std::vector<std::string> names;

   for (const std::string& part : split(text, ','))
   {
      if (std::string name = trimmed(part); !name.empty())
      {
         names.push_back(name);
      }
   }

   return names;
}

} // namespace

ScriptSettingsPanel::ScriptSettingsPanel(ScriptsPage& page) : page_(page)
{
}

void ScriptSettingsPanel::set(const std::string& key, const std::optional<json::Value>& value)
{
   page_.change("Settings", [&](ScriptProject& project, const ScriptSurroundings&)
   {
      project.set(key, value, "setting " + key);
   });
}

void ScriptSettingsPanel::set_file(const std::string& key, const std::string& text)
{
   page_.change("Settings", [&](ScriptProject& project, const ScriptSurroundings&)
   {
      std::string path = manifests::is_absolute(text) ? relative_path(text, project.path().parent_path()) : text;
      project.set(key, text_or_nothing(path), "setting " + key);
   }, true);
}

Node ScriptSettingsPanel::view()
{
   if (page_.project() == nullptr)
   {
      return nodes::column({});
   }

   const json::Object& manifest = page_.project()->manifest();

   return nodes::scroll(nodes::column({
      build_settings(manifest),
      glitches(manifest),
      machine(manifest),
      nodes::group("Tools", page_.tools()),
      nodes::label(page_.checked()->summary),
   }));
}

Node ScriptSettingsPanel::build_settings(const json::Object& manifest)
{
   // A field whose text is the setting; an empty one removes it.
   auto file_field = [&](const char* label, const char* key, const char* tip)
   {
      return nodes::text(label, manifest.text_or(key, ""),
                         [this, key = std::string(key)](const std::string& path) { set_file(key, path); })
         .with({.tip = tip});
   };

   const bool* warns = manifest.get("warn_unused").flag();

   return nodes::group("Build settings", nodes::column({
      nodes::text("Game", manifest.text_or("game", ""),
                  [this](const std::string& name) { set("game", text_or_nothing(name)); })
         .with({.tip = "The build variant: blocks with when game(...) for it are compiled (empty: base)"}),
      nodes::text("Games", join(manifest.texts("games"), ", "), [this](const std::string& text)
      {
         std::vector<std::string> names = names_in(text);
         set("games", names.empty() ? std::nullopt : std::optional<json::Value>(json::Array::of(names)));
      }).with({.tip = "The variants there are, with commas between; when game(...) may name only these (empty: any)"}),
      nodes::number("Stack depth", manifest.integer("stack_depth", kDefaultDepth), 1, kMaxDepth,
                    [this](int64_t depth) { set("stack_depth", depth); })
         .with({.tip = "How deep scripts may call each other; deeper calls are errors"}),
      file_field("Assets", "assets", "The game's asset manifest, relative to the scripts manifest: references to "
                                     "texts are checked (empty: not checked)"),
      file_field("World", "world", "The game's world, relative to the scripts manifest: the names of maps are checked "
                                   "(empty: not checked)"),
      nodes::number("Object base", manifest.integer("object_base", 0), 0, ScriptSettings::kMaxObjectBase,
                    [this](int64_t base)
      {
         set("object_base", base == 0 ? std::nullopt : std::optional<json::Value>(base));
      }).with({.tip = "The number the first object of a map has"}),
      nodes::check("Warn about unused flags and variables", warns == nullptr || *warns, [this](bool is_on)
      {
         set("warn_unused", is_on ? std::nullopt : std::optional<json::Value>(false));
      }),
   }));
}

std::optional<Node> ScriptSettingsPanel::glitches(const json::Object& manifest)
{
   const json::Object* given = manifest.child("glitches");

   if (given == nullptr || given->empty())
   {
      return std::nullopt;
   }

   std::vector<Node> checks;

   for (const auto& [name, value] : *given)
   {
      const bool* is_on = value.flag();
      checks.push_back(nodes::check(name, is_on != nullptr && *is_on, [this, name, all = *given](bool wanted)
      {
         json::Object changed = all;
         changed.set(name, wanted);
         set("glitches", json::Value(changed));
      }).with({.tip = "Ticked, blocks with when glitch(...) compile the glitch, else the fix"}));
   }

   return nodes::group("Glitches", nodes::column(std::move(checks)));
}

Node ScriptSettingsPanel::machine(const json::Object& manifest)
{
   const json::Object* found = manifest.child("vm");
   json::Object given = found != nullptr ? *found : json::Object();
   std::vector<Node> choices;

   for (const ScriptSettings::MachineSwitch& item : ScriptSettings::machine_switches())
   {
      std::vector<std::string> names;

      for (const auto& [name, bits] : item.values)
      {
         names.push_back(name);
      }

      auto text = kSwitches.find(item.name);
      SwitchText shown = text != kSwitches.end() ? text->second : SwitchText{item.name.c_str(), ""};
      std::string standard = names.front();

      choices.push_back(nodes::choice(shown.label, names, given.text_or(item.name, standard),
                                      [this, given, standard, key = item.name](const std::string& value)
      {
         json::Object changed = given;

         // The engine's own behavior is left out of the manifest.
         changed.remove(key);

         if (value != standard)
         {
            changed.set(key, value);
         }

         set("vm", changed.empty() ? std::nullopt : std::optional<json::Value>(changed));
      }).with({.tip = shown.tip}));
   }

   return nodes::group("Script machine", nodes::column(std::move(choices)));
}

} // namespace jasper
