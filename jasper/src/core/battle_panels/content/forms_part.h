/// @file
/// The forms of a species: what each changes, and when it is taken.
#pragma once

#include <string>

#include "battle_panels/row_part.h"
#include "battles/content/growth_edits.h"

namespace jasper::battle_edits::views
{

class FormsPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   explicit FormsPart(BattlePanel& panel);

   Node node(const BattleProject& battle, const std::string& species);

private:
   void remove(const std::string& species, const std::string& name) const;
   void rename(const std::string& species, const std::string& old) const;
   Node form(const BattleProject& battle, const std::string& species, const FormRow& row) const;

   BattlePanel& panel_;
   RowPart rows_;
};

} // namespace jasper::battle_edits::views
