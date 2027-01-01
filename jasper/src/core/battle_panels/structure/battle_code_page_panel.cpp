/// @file
/// The Text panel: which code page the battle's texts are written in.
#include <algorithm>
#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "collections.h"
#include "documents/document.h"
#include "pages/battle_page.h"
#include "pages/engine_folder.h"
#include "pages/project_manifest.h"
#include "project/code_page_edits.h"
#include "project/game_texts.h"
#include "scripts/script_language.h"
#include "scripts/script_machine.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr size_t kShown = 40;

/// The game's code page, and the characters its texts use that have no code.
std::vector<Node> state_of(const BattleProject& battle, const std::filesystem::path& manifest)
{
   std::vector<Node> lines;

   try
   {
      std::filesystem::path engine = battle.engine()();
      std::unique_ptr<Document> project = Document::open(manifest, kProjectSchema);
      const json::Object& data = project->data();
      std::string language = code_page_edits::language(data);
      std::optional<std::filesystem::path> own = code_page_edits::page_file(data, manifest);
      std::string name = data.text_or("name", project_manifest::game_folder(manifest).filename().string());
      lines.push_back(nodes::label(message(
         "Game: ", name, ". Language: ", language.empty() ? "none named (ASCII)" : language, ". Code page: ",
         own ? own->filename().string() : "the engine's default page", ".")));

      CodePage page = project_manifest::code_page(data, manifest).value_or(engine_folder::default_page(engine));
      game_texts::Missing missing = game_texts::missing(
         game_texts::of_project(data, manifest, ScriptLanguage(ScriptMachine::of_engine(engine))), page);
      std::vector<std::string> characters = mapped(missing, [](const auto& one) { return one.first; });
      bool is_cut = characters.size() > kShown;
      characters.resize(std::min(characters.size(), kShown));
      lines.push_back(missing.empty()
                         ? fields::note("Every character the game's saved texts use has a code.")
                         : nodes::label(message(missing.size(),
                                                " character(s) the game's saved texts use have no code: ",
                                                join(characters, " "), is_cut ? " ..." : ""), TextStyle::Error));
   }
   catch (const StudioError& error)
   {
      lines.push_back(nodes::label(message("The project's code page cannot be read: ", error.what()),
                                   TextStyle::Error));
   }

   return lines;
}

class BattleCodePagePanel : public BattlePanel
{
public:
   explicit BattleCodePagePanel(BattlePage& page) : BattlePanel(page, "text", "Text")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::optional<std::filesystem::path> manifest = project_manifest::find(battle.battle().path());
      std::vector<Node> parts = {
         fields::note("Every text of the game is encoded with its code page: one 8-bit code per character of its "
                      "language. The page belongs to the project; it is edited in the project's Code page panel."),
      };

      if (manifest)
      {
         append(parts, state_of(battle, *manifest));
      }
      else
      {
         parts.push_back(nodes::label("This battle data is not inside a game (no reference/project.json in its folder "
                                      "or above it): its texts use the engine's default code page."));
      }

      parts.push_back(fields::row({
         nodes::button("Open the code page", [this] { page().on_show_code_page(); })
            .with({.enabled = manifest && page().on_show_code_page}),
         nodes::button("Check again", [this] { refresh(); }),
      }));
      return fields::page(parts);
   }
};

} // namespace

std::unique_ptr<BattlePanel> battle_code_page_panel(BattlePage& page)
{
   return std::make_unique<BattleCodePagePanel>(page);
}

} // namespace jasper::battle_edits::views
