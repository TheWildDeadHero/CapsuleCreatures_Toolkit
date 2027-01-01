/// @file
/// A small battle on its page, with an engine beside it, in a folder that goes with it.
#pragma once

#include <algorithm>
#include <string>

#include "battle_panels/battle_panel.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/content/learnsets.h"
#include "pages/battle_page.h"
#include "panels/silent_host.h"
#include "test_world.h"

namespace jasper::tests
{

struct TestBattle
{
   TestBattle()
   {
      files.write("engine/src/script/script_vm.json", "{}");
      files.write("engine/assets/text/ascii.codepage.json", R"({
         "schema": "capsule.codepage/1", "id": "tiny", "name": "Tiny", "map": {}, "aliases": {},
         "ranges": [{"first": "0x20", "chars": " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ"},
                    {"first": "0x5B", "chars": "[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"}]
      })");
      files.write("game/note.txt", "");
      battle_edits::BattleProject::create(files.path("game/battle.json"));
      page.set_host(&host);
      page.on_status = [this](const std::string& line) { status = line; };
      page.open(files.path("game/battle.json"));
      project().edit("Entries", [this]
      {
         namespace kinds = battle_edits::battle_kinds;
         battle_edits::battle_entries::add(project(), kinds::kMoves, {"Hit"});
         battle_edits::battle_entries::add(project(), kinds::kMoves, {"Glare"});
         battle_edits::battle_entries::add(project(), kinds::kPassives, {"Calm"});
         battle_edits::battle_entries::add(project(), kinds::kItems, {"Tonic"});
         battle_edits::battle_entries::add(project(), kinds::kSpecies, {"Sprig"});
         battle_edits::learnsets::learn(project(), "Sprig", 1, "Hit");
      });
   }

   battle_edits::BattleProject& project() const
   {
      return *page.project();
   }

   /// A panel, brought to the front.
   template <typename T = battle_edits::views::BattlePanel>
   T& panel(const std::string& id)
   {
      page.show_panel(id);

      for (Panel* one : page.inner_panels())
      {
         auto* found = dynamic_cast<T*>(one);

         if (found != nullptr && found->id() == id)
         {
            return *found;
         }
      }

      throw DocumentError("there is no panel " + id);
   }

   /// Whether a view shows a text.
   static bool shows(const Node& view, const std::string& text)
   {
      return std::ranges::any_of(labels_of(view), [&](const std::string& label)
      {
         return label.find(text) != std::string::npos;
      });
   }

   TestWorld files;
   SilentHost host;
   BattlePage page;
   std::string status;
};

} // namespace jasper::tests
