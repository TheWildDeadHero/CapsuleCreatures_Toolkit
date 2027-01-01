/// @file
/// The values of a record a preview starts from.
#pragma once

#include <map>
#include <optional>
#include <string>

#include "battle_panels/battle_panel.h"
#include "battles/battle_project.h"

namespace jasper::battle_edits::views
{

/// A species and what its roles hold, typed by the person.
class RecordValues
{
public:
   /// @param key  the name of its table
   RecordValues(BattlePanel& panel, std::string key);

   /// Its controls.
   Node node(const BattleProject& battle);

   /// The species, or nothing for none.
   std::optional<std::string> species() const;

   /// What the roles hold; throws DocumentError when something typed isn't a number.
   json::Object values(const BattleProject& battle) const;

   /// A whole number as typed: decimal or 0x....
   static std::optional<int64_t> number_of(const std::string& text);

private:
   std::string typed_for(const std::string& role) const;

   BattlePanel& panel_;
   std::string key_;
   std::map<std::string, std::string> typed_;
   std::optional<std::string> species_;
   std::string more_;   ///< Values of roles nothing reads, "ROLE=V ...".
};

} // namespace jasper::battle_edits::views
