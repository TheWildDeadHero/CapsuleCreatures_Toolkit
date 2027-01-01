/// @file
/// The transformations of a species, and a trial of them.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/row_part.h"
#include "battles/structure/transformation.h"

namespace jasper::battle_edits::views
{

/// A check box for each trigger a transformation can be looked at on.
/// @param on   those the rule says, if it does
/// @param set  takes the changed ones, null for none
Node trigger_checks(const std::optional<std::vector<std::string>>& on,
                    const std::function<void(const json::Value&)>& set);

class TransformsPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   explicit TransformsPart(BattlePanel& panel);

   Node node(const BattleProject& battle, const std::string& species);

private:
   void set(const std::string& species, int row, const std::string& field, const json::Value& value) const;
   void change(const std::string& species, int row, int column, const std::string& text) const;
   Node trial(const BattleProject& battle, const std::string& species);
   Node context_field(const ContextRow& row);
   std::string result(const BattleProject& battle, const std::string& species) const;

   BattlePanel& panel_;
   RowPart rules_;

   /// What the trial is given.
   json::Object context_;
   std::string trigger_;
   std::optional<std::string> item_;
   int64_t level_ = 1;
   std::string other_roles_;
};

} // namespace jasper::battle_edits::views
