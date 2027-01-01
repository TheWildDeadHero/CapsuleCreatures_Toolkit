/// @file
/// Opening and making games: what the File menu does, and what the World page shows while there is no world.
///
/// Whatever replaces what is open asks about unsaved changes first.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "games/game_world.h"
#include "games/json_file.h"
#include "games/samples.h"
#include "games/templates.h"
#include "panels/panel.h"
#include "settings/user_settings.h"

namespace jasper
{

class Studio;

class GameCommands : public Panel
{
public:
   /// @param studio    the Studio they work on, which must outlive them
   /// @param settings  remembers the engine that was used last
   GameCommands(Studio& studio, const ProgramFiles& program, UserSettings& settings);

   /// Asks about unsaved changes, then goes on unless the user cancels. Without it they are lost.
   std::function<void(std::function<void()> then)> on_settle;

   /// Called when another game is open, before what shows it is drawn again.
   std::function<void(const std::filesystem::path& file)> on_opened;

   /// What the World page shows without a world.
   Node view() override;

   /// Opens a game or a world. A game made with an older release is upgraded first, if the user agrees.
   /// @param then  goes on when it is open; may be empty
   void open(const std::filesystem::path& file, std::function<void()> then = {});

   /// Opens the game again, as it is on the disk now, with the same page in front. Unsaved changes are lost.
   void open_again(std::function<void()> then);

   /// Asks which file to open.
   void choose_file();

   /// Shows a data file in a window of its own, to look at; empty: there is none.
   std::function<void(JsonFile)> on_show_data;

   /// Asks for a JSON file to look at.
   void view_data_file();

   /// Shows a file that a page was asked to open and that is something else.
   /// @param what  what the page wanted
   void show_other_file(const std::filesystem::path& path, const std::string& what);

   void new_game();
   void open_sample();

   /// Copies the chosen parts of a template into a folder as battle data.
   /// @param then  goes on with the battle's file
   void new_battle(std::function<void(std::filesystem::path)> then);

   /// Makes an empty world for the open game.
   void create_world();

   /// Names another world in the open game, imported into it when it is outside.
   void add_world();

private:
   /// What the forms for a new folder ask, with a list of what it is made from.
   struct NewFolder;

   /// What the form for new battle data asks.
   struct NewBattle;

   void settle(std::function<void()> then) const;
   void ask_battle(std::shared_ptr<NewBattle> asked, std::function<void(std::filesystem::path)> then);
   static Node battle_form(const std::shared_ptr<NewBattle>& asked, const Panel& panel,
                           const std::function<void()>& browse);

   /// Opens a file whose changes are settled already.
   void open_settled(const std::filesystem::path& file, const std::function<void()>& then);
   void open_upgraded(const std::filesystem::path& file, const std::function<void()>& then);

   /// Reads the opened game's plugins and tells which are there.
   void greet_plugins();

   void show_data(const std::filesystem::path& path);

   /// Goes on once it is known which templates the open game's plugins add.
   void with_templates(std::function<void()> then);

   /// The battle data templates of the program, the engine and the open game's plugins.
   templates::Found all_templates() const;

   /// Shows a form for a new folder until it worked or is cancelled.
   /// @param make  makes the folder and gives the game's project manifest
   void ask_folder(const std::string& title, const std::string& action, std::shared_ptr<NewFolder> asked,
                   std::function<std::filesystem::path()> make, std::function<void()> then);

   /// The folder an engine is in, or an empty path.
   std::filesystem::path engine() const;
   void remember_engine(const std::filesystem::path& file);

   /// Brings the World page to the front with the map its world starts on.
   /// @return whether there is one
   bool show_start_map(const std::string& before);

   /// The open game's project manifest, or nothing, which is told.
   std::optional<std::filesystem::path> game(const std::string& title) const;
   void add_world(const std::filesystem::path& source);
   void run_add(std::shared_ptr<Document> project, const std::filesystem::path& source,
                const std::optional<game_world::Choice>& chosen);

   Studio& studio_;
   ProgramFiles program_;
   UserSettings& settings_;
};

} // namespace jasper
