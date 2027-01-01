/// @file
/// See game_texts.h.
#include "project/game_texts.h"

#include <algorithm>
#include <array>

#include "compilers/battle_manifest.h"
#include "compilers/battle_terms.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "scripts/script_lexer.h"
#include "text.h"

namespace jasper::game_texts
{

namespace
{

using Uses = std::vector<Use>;

/// A list of the battle data and the word for one of its entries.
struct Kind
{
   const char* key;
   const char* word;
};

constexpr std::array<Kind, 12> kKinds = {{
   {"types", "type"}, {"categories", "category"}, {"moves", "move"}, {"species", "species"}, {"parties", "party"},
   {"presenters", "presenter"}, {"passives", "passive"}, {"items", "item"}, {"statuses", "status"},
   {"weathers", "weather"}, {"traits", "trait"}, {"formats", "format"},
}};

/// The lists of conditions.
constexpr std::array<Kind, 3> kConditions = {{
   {"volatiles", "volatile"}, {"side_conditions", "side condition"}, {"field_conditions", "field condition"},
}};

/// The texts a presenter says, and the lists whose entries have an object of texts.
constexpr const char* kPresenters = "presenters";
constexpr std::array<const char*, 3> kPresenterTexts = {"intro", "defeat", "victory"};
constexpr std::array<std::string_view, 2> kWithTexts = {"statuses", "weathers"};

/// A manifest, or nothing when it cannot be read.
std::optional<json::Object> read(const std::filesystem::path& file)
{
   try
   {
      return json::load(file);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

/// A value inside a place's name, as Python shows it.
std::string shown(const json::Object& entry, std::string_view key)
{
   return json::words(entry.get(key));
}

/// The texts of an object, each with markup.
void add_all(Uses& uses, const std::string& where, const json::Object* texts)
{
   if (texts == nullptr)
   {
      return;
   }

   for (const auto& [key, value] : *texts)
   {
      if (value.text() != nullptr)
      {
         uses.push_back({message(where, " ", key), *value.text(), true});
      }
   }
}

void add_assets(Uses& uses, const json::Object& data)
{
   for (const json::Object* asset : data.objects("assets"))
   {
      if (const std::string* text = asset->text("text"); text != nullptr && asset->get("kind").is("text"))
      {
         uses.push_back({message("assets: ", shown(*asset, "key")), *text});
      }
   }
}

void add_battle_entries(Uses& uses, const json::Object& data)
{
   for (const Kind& kind : kKinds)
   {
      for (const json::Object* entry : data.objects(kind.key))
      {
         std::string where = message("battle: ", kind.word, " ", shown(*entry, "name"));

         if (const std::string* name = entry->text("name"))
         {
            uses.push_back({where, *name});
         }

         for (const char* key : kPresenterTexts)
         {
            if (const std::string* text = entry->text(key);
                text != nullptr && kind.key == std::string_view(kPresenters))
            {
               uses.push_back({message(where, " ", key), *text, true});
            }
         }

         if (std::ranges::find(kWithTexts, kind.key) != kWithTexts.end())
         {
            add_all(uses, where, entry->child("texts"));
         }
      }
   }

   for (const Kind& kind : kConditions)
   {
      for (const json::Object* entry : data.objects(kind.key))
      {
         if (const std::string* name = entry->text("name"))
         {
            std::string where = message("battle: ", kind.word, " ", *name);
            uses.push_back({where, *name});
            add_all(uses, where, entry->child("texts"));
         }
      }
   }

   add_all(uses, "battle: message", data.child("messages"));
}

/// The labels of numbers the battle shows. What has none shows its name, or its stat's label.
void add_battle_labels(Uses& uses, const json::Object& data)
{
   for (const json::Object* stat : data.objects("stats"))
   {
      if (const std::string* label = stat->text("label"))
      {
         uses.push_back({message("battle: stat ", shown(*stat, "name"), " label"), *label});
      }
   }

   for (const json::Object* stage : data.objects("stages"))
   {
      const json::Value& name = stage->contains("name") ? stage->get("name") : stage->get("stat");

      if (const std::string* label = stage->text("label"))
      {
         uses.push_back({message("battle: stage ", json::words(name), " label"), *label});
      }
      else if (!stage->contains("stat") && name.text() != nullptr)
      {
         uses.push_back({message("battle: stage ", *name.text(), " name"), *name.text()});
      }
   }

   for (const json::Object* resource : data.objects("resources"))
   {
      if (const std::string* name = resource->text("name"))
      {
         const std::string* label = resource->contains("label") ? resource->text("label") : name;

         if (label != nullptr)
         {
            uses.push_back({message("battle: resource ", *name, " label"), *label});
         }
      }
   }
}

void add_battle(Uses& uses, json::Object data, const std::filesystem::path& file)
{
   // Without a structure manifest the battle data is read as it is.
   const std::string* structure = data.text(battle_manifest::kStructureKey);

   if (structure != nullptr && !structure->empty())
   {
      if (std::optional<json::Object> more = read(file.parent_path() / *structure))
      {
         for (const auto& [key, value] : *more)
         {
            if (key != "schema")
            {
               data.set(key, value);
            }
         }
      }
   }

   add_battle_entries(uses, data);
   add_battle_labels(uses, data);

   if (!data.get("schema").is(battle_manifest::kSchema))
   {
      return;
   }

   for (const auto& [name, term] : battle_terms::shown(data))
   {
      uses.push_back({message("battle: term ", name, " (", kOneForm, ")"), term.one});
      uses.push_back({message("battle: term ", name, " (", kManyForm, ")"), term.many});
   }
}

void add_locations(Uses& uses, const json::Object& data)
{
   const json::Object* locations = data.child("locations");

   for (const auto& [key, value] : locations != nullptr ? *locations : json::Object())
   {
      const std::string* name = value.object() != nullptr ? value.object()->text("name") : nullptr;

      if (name != nullptr)
      {
         uses.push_back({message("world: location ", key), *name});
      }
   }
}

void add_scripts(Uses& uses, const json::Object& data, const std::filesystem::path& file,
                 const ScriptLanguage& language)
{
   for (const std::string& source : data.texts("sources"))
   {
      try
      {
         std::string text = read_text_file(file.parent_path() / source);

         for (const ScriptToken& token : script_lexer::tokens(text, source, language.keywords))
         {
            if (token.kind == ScriptToken::Kind::Text)
            {
               uses.push_back({message("scripts: ", source, " line ", token.line), token.text});
            }
         }
      }
      catch (const StudioError&)
      {
         // The Scripts page tells what is wrong with it.
      }
   }
}

/// A text without what stands in braces.
std::string without_markup(const std::string& text)
{
   constexpr std::string_view kBraces = "{}";
   std::string plain;
   size_t position = 0;

   while (position < text.size())
   {
      size_t open = text.find('{', position);

      if (open == std::string::npos)
      {
         break;
      }

      size_t end = text.find_first_of(kBraces, open + 1);
      plain += text.substr(position, open - position);
      bool is_item = end != std::string::npos && text[end] == '}';
      plain += is_item ? "" : "{";
      position = is_item ? end + 1 : open + 1;
   }

   return plain + text.substr(std::min(position, text.size()));
}

} // namespace

std::vector<Use> of_project(const json::Object& project, const std::filesystem::path& manifest,
                            const std::optional<ScriptLanguage>& language)
{
   project_manifest::Files files = project_manifest::files(project, manifest);
   Uses uses;

   auto with_file = [&](const char* key, const auto& add)
   {
      auto found = files.find(key);
      std::optional<json::Object> data = found != files.end() ? read(found->second) : std::nullopt;

      if (data)
      {
         add(*data, found->second);
      }
   };

   using File = std::filesystem::path;
   with_file("maps", [&](const json::Object& data, const File&) { add_locations(uses, data); });
   with_file("assets", [&](const json::Object& data, const File&) { add_assets(uses, data); });

   if (language)
   {
      with_file("scripts",
                [&](const json::Object& data, const File& file) { add_scripts(uses, data, file, *language); });
   }

   with_file("battle", [&](const json::Object& data, const File& file) { add_battle(uses, data, file); });
   return uses;
}

Missing missing(const std::vector<Use>& uses, const CodePage& page)
{
   Missing missing;

   for (const Use& use : uses)
   {
      for (const std::string& character : page.missing_plain(use.has_markup ? without_markup(use.text) : use.text))
      {
         auto found = std::ranges::find(missing, character, &Missing::value_type::first);

         if (found == missing.end())
         {
            missing.emplace_back(character, std::vector<std::string>{});
            found = missing.end() - 1;
         }

         found->second.push_back(use.where);
      }
   }

   return missing;
}

} // namespace jasper::game_texts
