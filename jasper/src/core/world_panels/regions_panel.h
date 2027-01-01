/// @file
/// The Regions tab: the worlds tree (worlds, their regions, their subregions and the maps in each) and the rules every
/// level gives its maps. The table says where each value comes from, for a level as for a map.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "world_panels/world_panel.h"
#include "worlds/world_regions.h"

namespace jasper
{

class RegionsPanel : public WorldPanel
{
public:
   using WorldPanel::WorldPanel;

   /// @name Keys of its list and tables
   ///@{
   static constexpr const char* kTree = "tree";
   static constexpr const char* kRules = "rules";
   static constexpr const char* kMapRules = "map rules";
   ///@}

   Node view() override;

private:
   /// An entry of the tree: a level, or a map when it has no kind.
   struct Spot
   {
      std::optional<LevelKind> kind;
      std::string name;

      bool operator==(const Spot&) const = default;

      /// The kind and the name, e.g. "region north".
      std::string id() const;
   };

   using SetRule = std::function<void(const TreeRule& rule, const json::Value& value)>;

   /// @name The tree
   ///@{
   static void add_spots(const std::vector<LevelNode>& nodes, std::vector<Spot>& spots);
   static std::vector<ListEntry> entries_of(const std::vector<LevelNode>& nodes);

   /// Lets go of what an undo or another tab has taken away.
   void settle(const std::vector<Spot>& spots);
   void choose(std::optional<Spot> spot);
   Node tree_view(const std::vector<LevelNode>& nodes, const std::vector<Spot>& spots);
   Node add_button(LevelKind kind);

   /// The level a new one goes into: the chosen one of the kind above it, or the one above the chosen.
   std::string level_above(LevelKind kind) const;

   /// The chosen level, or nothing when none or a map is chosen.
   std::optional<LevelRef> chosen_level() const;
   void add(LevelKind kind);
   void rename();
   void remove();
   void move();
   ///@}

   /// @name The rules
   ///@{
   Node rules_view();
   std::vector<Node> level_view(const LevelRef& level, const Node& advanced);
   std::vector<Node> map_view(const std::string& name, const Node& advanced);
   Node rule_table(const std::vector<RuleValue>& rows, std::string RegionsPanel::* chosen);

   /// The field of a rule's own value, with the values to pick from.
   std::vector<Node> rule_field(const std::string& label, const std::string& key, const json::Value& value,
                                const std::string& tip, const SetRule& set);

   /// The values a rule may have, where they can be listed.
   std::vector<std::string> offered(const TreeRule& rule) const;
   Node repeat_check();
   ///@}

   /// What the build refuses, found again after each change of the world or a map.
   std::optional<std::string> problem();

   /// A change that is taken back when the build would refuse it.
   void change_rules(const std::string& label, Document& document, const Change& work);

   std::optional<Spot> chosen_;

   /// The rules chosen in the table and in the advanced one (empty: none).
   std::string rule_;
   std::string map_rule_;
   bool shows_advanced_ = false;

   /// The subregion picked for a map (empty: the one it is in).
   std::string target_;

   /// The revisions the problem was found at.
   std::string checked_;
   std::optional<std::string> known_problem_;
};

} // namespace jasper
