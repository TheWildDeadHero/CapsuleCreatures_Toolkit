/// @file
/// Asks which maps and tilesets of another world to import, and shows what comes along.
#pragma once

#include <map>
#include <memory>
#include <string>
#include <vector>

#include "games/game_world.h"
#include "panels/panel.h"
#include "worlds/world.h"

namespace jasper
{

class ImportForm : public Panel
{
public:
   /// @param target     the world imported into, which must outlive the form's use
   /// @param source     the other world
   /// @param heading    what the import is for (empty: nothing)
   /// @param is_ticked  whether every map is ticked at first
   ImportForm(World& target, std::shared_ptr<World> source, const std::string& heading, bool is_ticked);

   Node view() override;

   /// What is ticked, in the other world's order.
   game_world::Choice choice() const;

   /// Why what is ticked can't be imported (empty: it can).
   std::string refusal() const;

private:
   std::vector<std::string> ticked(const std::vector<std::string>& names, const std::string& kind) const;
   Node list(const std::string& title, const std::vector<std::string>& names, const std::string& kind);

   /// Works out what the import would do.
   void look_ahead();

   World& target_;
   std::shared_ptr<World> source_;
   std::string heading_;

   /// Whether a map or tileset is ticked, by its kind and name.
   std::map<std::pair<std::string, std::string>, bool> ticks_;
   std::vector<std::string> preview_;
   std::string refusal_;
};

} // namespace jasper
