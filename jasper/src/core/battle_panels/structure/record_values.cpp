/// @file
/// The values of a record a preview starts from.
#include "battle_panels/structure/record_values.h"

#include <utility>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "battles/previews/record_preview.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kHexStart = "0x";
constexpr int kHexBase = 16;
constexpr int kDecimalBase = 10;

} // namespace

RecordValues::RecordValues(BattlePanel& panel, std::string key) : panel_(panel), key_(std::move(key))
{
}

Node RecordValues::node(const BattleProject& battle)
{
   std::vector<std::string> names = {fields::kNone};
   append(names, battle.names(battle_kinds::kSpecies));

   if (!species_ || !contains(names, *species_))
   {
      species_ = names.size() > 1 ? names[1] : names.front();
   }

   std::vector<std::string> roles = record_previews::input_roles(battle);
   TableNode table = {};
   table.columns = {{.title = "Role"}, {.title = "Value", .is_text = true}};
   table.rows = mapped(roles, [&](const std::string& role) { return Cells{{role}, {typed_for(role)}}; });
   table.commit = [this, roles](int row, int, const std::string& text)
   {
      typed_[at(roles, row)] = trimmed(text);
      panel_.refresh();
   };
   return nodes::column({
      nodes::row({fields::choice("Species", names, species_, [this](const std::string& name)
      {
         species_ = name;
         panel_.refresh();
      })}),
      Node{std::move(table)}.with({.key = key_ + " values"}),
      nodes::text("More roles", more_, [this](const std::string& text)
      {
         more_ = trimmed(text);
         panel_.refresh();
      }).with({.tip = "ROLE=V ... (roles no expression reads)"}),
   });
}

std::optional<std::string> RecordValues::species() const
{
   return species_ == fields::kNone ? std::nullopt : species_;
}

json::Object RecordValues::values(const BattleProject& battle) const
{
   json::Object found;

   for (const std::string& role : record_previews::input_roles(battle))
   {
      std::string text = typed_for(role);
      std::optional<int64_t> number = number_of(text);

      if (!number)
      {
         deny(role, ": a whole number (decimal or 0x...), got ", battles::quote(text));
      }

      found.set(role, *number);
   }

   for (const std::string& pair : split(more_, ' '))
   {
      if (pair.empty())
      {
         continue;
      }

      auto [role, text] = split_once(pair, '=');
      std::optional<int64_t> number = number_of(text);

      if (!number)
      {
         deny("more roles look like seed=12345, got ", battles::quote(pair));
      }

      found.set(role, *number);
   }

   return found;
}

std::optional<int64_t> RecordValues::number_of(const std::string& text)
{
   std::string number = lowered(trimmed(text));
   bool is_hex = number.starts_with(kHexStart);
   return whole_number(is_hex ? number.substr(std::string_view(kHexStart).size()) : number,
                       is_hex ? kHexBase : kDecimalBase);
}

std::string RecordValues::typed_for(const std::string& role) const
{
   auto found = typed_.find(role);
   return found == typed_.end() || found->second.empty() ? "0" : found->second;
}

} // namespace jasper::battle_edits::views
