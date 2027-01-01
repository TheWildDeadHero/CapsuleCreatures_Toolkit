/// @file
/// The Placeholders tab of the Scripts page: the names and terms the game's texts may use.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "panels/panel.h"
#include "scripts/placeholder_edits.h"

namespace jasper
{

class ScriptsPage;

class PlaceholdersPanel : public Panel
{
public:
   /// @name The keys of its tables
   ///@{
   static constexpr const char* kPlaceholders = "placeholder list";
   static constexpr const char* kTerms = "term list";
   ///@}

   explicit PlaceholdersPanel(ScriptsPage& page);

   Node view() override;

private:
   using Row = placeholder_edits::Row;
   using TermRow = placeholder_edits::TermRow;

   Node placeholder_table(const std::vector<Row>& rows);
   Node placeholder_buttons();
   void commit(const Row& row, int column, const std::string& text);
   void add();
   void remove();
   void move(int step);

   Node term_table(const std::vector<TermRow>& rows);
   Node term_buttons();
   void set_term(const std::string& concept_name, const std::string& word, const std::string& plural);
   void add_term();
   void remove_term();

   ScriptsPage& page_;

   /// @name The names picked (empty: none)
   ///@{
   std::string picked_;
   std::string picked_term_;
   ///@}
};

} // namespace jasper
