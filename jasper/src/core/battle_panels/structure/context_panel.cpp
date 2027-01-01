/// @file
/// The Battle context panel: what the game tells a battle when it starts.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/contexts.h"
#include "battles/structure/named_list.h"
#include "compilers/battles/battle_context.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "The game fills a battle's context when it sets the battle up (battle::Setup::context: the encounter method that "
   "started it, the map's kind, its kind of battle); effect logic compares it with these names, a recruit device's "
   "logic for example (`if field.map_kind == deep { recruit holder 35; }`). The time of day is the game's clock. "
   "Encounter methods and map kinds are the world's, in its order. Changing one name in its place renames it: the "
   "logic and the plugins' data naming it follow; a name still in use cannot be taken out.";

class ContextPanel : public BattlePanel
{
public:
   explicit ContextPanel(BattlePage& page) : BattlePanel(page, "battle_context", "Battle context")
   {
   }

   void reset() override
   {
      BattlePanel::reset();
      result_.clear();
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<Node> parts = {fields::note(kNote)};

      for (const auto& [key, read] : contexts::reads())
      {
         parts.push_back(field(battle, key, read));
      }

      Node copy = nodes::button("Copy from a world", [this] { copy_from_world(); })
                     .with({.tip = "Fill the encounter methods and map kinds from a world manifest"});
      parts.push_back(nodes::row({std::move(copy)}));
      parts.push_back(nodes::label(result_).with({.key = "result"}));
      return fields::page(parts);
   }

private:
   Node field(const BattleProject& battle, const std::string& key, const std::string& read)
   {
      bool is_given = contexts::is_given(battle, key);
      return nodes::row({
         fields::names(message(key, " (", read, ")"), contexts::names(battle, key),
                       [this, key](const std::vector<std::string>& names) { set(key, names); })
            .with({.key = key, .tip = message("Names in order, comma separated (", read, " == NAME)"), .fills = true}),
         nodes::button("Clear", [this, key]
         {
            edit("Clear battle context " + key, [&] { contexts::set_names(project(), key, std::nullopt); });
         }).with({.key = "clear " + key, .tip = "Take the list out", .enabled = is_given}),
      });
   }

   void set(const std::string& key, const std::vector<std::string>& names)
   {
      std::vector<std::string> before = contexts::names(project(), key);

      if (names == before && (names.empty() || contexts::is_given(project(), key)))
      {
         return;
      }

      std::vector<std::string> followed;
      bool is_done = edit("Battle context " + key,
                          [&] { followed = contexts::set_names(project(), key, names); });
      std::optional<std::pair<std::string, std::string>> renamed = contexts::renamed(before, names);

      if (is_done && renamed)
      {
         bool is_worlds = key == battles::battle_context::kEncounterMethods ||
                          key == battles::battle_context::kMapKinds;
         result_ = message("Renamed ", renamed->first, " to ", renamed->second, ": ", followed.size(),
                           " place(s) naming it followed.",
                           is_worlds ? " The world names its own list: rename it there too." : "");
         refresh();
      }
   }

   void copy_from_world()
   {
      ask_file({.title = "World manifest", .extensions = {"json"}, .name = "world.json"},
               [this](const std::filesystem::path& path)
      {
         try_change("World manifest", [&]
         {
            json::Value read = json::load(path);

            if (read.object() == nullptr)
            {
               deny(path.string(), ": not a world manifest");
            }

            const json::Object& world = *read.object();
            edit("Battle context from the world", [&] { contexts::take_from(project(), world); });
            std::vector<std::string> differences = contexts::differences(project(), world);
            result_ = differences.empty() ? "The battle context agrees with the world." : join(differences, "; ");
         });
      });
   }

   std::string result_;
};

} // namespace

std::unique_ptr<BattlePanel> context_panel(BattlePage& page)
{
   return std::make_unique<ContextPanel>(page);
}

} // namespace jasper::battle_edits::views
