/// @file
/// The Encounters tab: how creatures are met in the world, and which of them each map's encounter tables give.
///
/// encounters_panel.cpp holds the files and the world's settings, encounter_tables_view.cpp the tables and their
/// entries.
#pragma once

#include <functional>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "world_edits/encounter_edits.h"
#include "world_panels/map_panel.h"

namespace jasper
{

class EncountersPanel : public MapPanel
{
public:
   using MapPanel::MapPanel;

   /// @name Keys of its controls
   ///@{
   static constexpr const char* kFiles = "encounter files";
   static constexpr const char* kMethods = "methods";
   static constexpr const char* kConditions = "conditions";
   static constexpr const char* kTables = "encounter tables";
   static constexpr const char* kEntries = "entries";
   static constexpr const char* kRemoveTable = "remove table";
   static constexpr const char* kRemoveEntry = "remove entry";
   ///@}

   /// The buttons for methods and for conditions are named alike: their keys end with the kind.
   static std::string button_key(encounter_edits::Named kind, const std::string& action);

   /// The file list's entry of the shared tables. A map's name has no '/', so none is called this.
   static constexpr const char* kShared = "/shared";

   /// Shows a map in the Map tab.
   std::function<void(const std::string& map)> on_show_map;

   Node view() override;
   void appear(const std::optional<std::string>& map) override;

private:
   using Named = encounter_edits::Named;

   /// Changes a file; it gets the file's data and the chosen table's place in it.
   using TableWork = std::function<void(json::Object& file, int table)>;

   /// Adds a table to a file and gives its place.
   using AddTable = std::function<int(json::Object& file)>;

   /// The species the battle data gives, or why there are none.
   struct FoundSpecies
   {
      int revision;   ///< The world's, when it was read.
      encounter_edits::KnownSpecies known;
      std::optional<std::string> error;
   };

   /// @name What is shown
   ///@{

   /// The file of the tables shown, or null when there is none yet or it can't be read.
   Document* file() const;
   std::vector<const json::Object*> tables() const;

   /// The chosen table, or nothing.
   std::optional<json::Object> chosen() const;
   const FoundSpecies& species();
   void show(bool is_shared, const std::string& map);
   ///@}

   /// @name Files and the world's settings
   ///@{
   Node files_view();
   Node world_view();
   Node battle_label();
   Node method_list();
   Node condition_list();

   /// A button for methods or conditions.
   static Node name_button(Named kind, const std::string& action, const std::string& tip,
                           std::function<void()> click);
   void choose_battle();
   void add_method();
   void edit_method();
   void add_condition();

   /// The chosen method or condition.
   std::string& chosen_name(Named kind);
   void rename(Named kind);
   void remove(Named kind);
   ///@}

   /// @name Tables
   ///@{
   Node tables_view();
   Node table_list();
   std::vector<TableNode::Cell> table_row(const json::Object& table, int cell_count) const;
   Node map_buttons();
   Node shared_buttons();
   Node properties();
   bool change_table(const std::string& label, const TableWork& work);
   void set_rate(const std::string& text);
   void add_table();

   /// Adds a table to a file, which is made when there is none, as one undo step.
   void add_to_file(const std::string& label, const std::function<Document&()>& find, const AddTable& add);
   void remove_table();
   void link();
   void add_shared();
   void rename_shared();
   void remove_shared();
   ///@}

   /// @name Entries
   ///@{
   Node entries_view(const std::vector<std::string>& conditions);
   Node entry_list(bool can_change);
   void set_entry(int row, int column, const std::string& text);
   void add_entry();
   void remove_entry();
   void move_entry(int delta);
   ///@}

   /// The problems of the map shown, or of the shared tables.
   std::vector<std::string> found_problems();

   /// Whether the tables maps share are shown instead of a map's.
   bool shows_shared_ = false;
   int table_ = 0;

   /// The chosen entry, or -1.
   int entry_ = -1;

   /// The chosen method and condition (empty: none).
   std::string method_;
   std::string condition_;

   /// The conditions the shares are told for.
   std::set<std::string> active_;

   std::optional<FoundSpecies> species_;

   /// What the compiler's words were found for, and they.
   std::string checked_;
   std::optional<std::string> error_;
};

} // namespace jasper
