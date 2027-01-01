/// @file
/// The parts below the record's table: what transfers give, and previews of reading and sending a record.
#include "battle_panels/structure/record_previews.h"

#include <filesystem>
#include <optional>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battles/previews/record_preview.h"
#include "battles/structure/record_transfer.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

/// The column of the first role; before it are the stat and the value of all roles.
constexpr int kFirstRole = 2;

Cells cells_of(const TransferDefaultRow& row)
{
   bool is_one = row.is_given && row.is_uniform && !row.values.empty();
   TextStyle style = row.is_given ? TextStyle::Normal : TextStyle::Muted;
   Cells cells = {{row.stat}, styled(is_one ? std::to_string(row.values.front().second) : "", style)};

   for (const auto& [role, value] : row.values)
   {
      cells.push_back(styled(std::to_string(value), style));
   }

   return cells;
}

std::string listed(const std::vector<std::string>& names)
{
   return names.empty() ? "none" : join(names, ", ");
}

} // namespace

Node transfer_defaults_node(BattlePanel& panel, const BattleProject& battle)
{
   std::vector<TransferDefaultRow> rows = record_transfer::defaults(battle);
   std::vector<std::string> roles = record_transfer::per_stat_roles(battle);
   TableNode table = {};
   table.columns = {{.title = "Stat"}, {.title = "All", .is_text = true}};
   table.rows = mapped(rows, cells_of);

   for (const std::string& role : roles)
   {
      table.columns.push_back({.title = role, .is_text = true});
   }

   table.commit = [&panel, rows, roles](int row, int column, const std::string& text)
   {
      std::optional<int64_t> value = fields::typed(text);

      if (!trimmed(text).empty() && (!value || *value < 0))
      {
         panel.refuse("Transfer defaults are whole numbers.");
         return;
      }

      std::optional<std::string> role = column < kFirstRole ? std::nullopt
                                                            : std::optional(at(roles, column - kFirstRole));
      panel.edit("Transfer default", [&]
      {
         record_transfer::set_default(panel.project(), at(rows, row).stat,
                                      value ? json::Value(*value) : json::Value(), role);
      });
   };
   return nodes::column({
      fields::note("A stat the sending game lacks. Grey: the engine's 0. Type a value; empty a cell to drop it."),
      Node{std::move(table)}.with({.key = "transfer defaults"}),
   });
}

DerivedPart::DerivedPart(BattlePanel& panel) : values_(panel, "derived")
{
}

Node DerivedPart::node(const BattleProject& battle)
{
   Node inputs = values_.node(battle);
   std::vector<std::vector<std::string>> rows;
   std::string text = "record_value(): what the engine reads (unstored and not-held roles are computed on read); "
                      "rederive(): what it writes into a stored derived role.";
   bool is_wrong = false;

   try
   {
      rows = mapped(record_previews::derived(battle, values_.species(), values_.values(battle)),
                    [](const DerivedRow& one)
      {
         return std::vector<std::string>{std::to_string(one.index), one.role, one.state,
                                         record_previews::text_of(one.value),
                                         record_previews::text_of(one.rederived)};
      });
   }
   catch (const StudioError& error)
   {
      text = error.what();
      is_wrong = true;
   }

   return nodes::split(true, {
      nodes::scroll(inputs),
      nodes::column({
         nodes::table({"#", "Role", "Read as", "record_value()", "rederive() writes"}, rows).with({.key = "derived"}),
         fields::note_or_error(text, is_wrong),
      }),
   });
}

TransferPart::TransferPart(BattlePanel& panel) : panel_(panel), values_(panel, "transfer")
{
}

Node TransferPart::node(const BattleProject& battle)
{
   Node sender = nodes::row({
      nodes::text("Sent by", sender_, [this](const std::string& text) { set_sender(trimmed(text)); })
         .with({.tip = "Empty: this battle data (its own record, canonical form)", .fills = true}),
      nodes::button("Browse", [this]
      {
         panel_.ask_file({.title = "Sending battle data", .extensions = {"json"}, .name = ""},
                         [this](const std::filesystem::path& path) { set_sender(path.string()); });
      }).with({.tip = "Another game's battle.json"}),
   });
   return nodes::split(true, {
      nodes::scroll(nodes::column({
         sender,
         values_.node(battle),
         nodes::row({nodes::button("Import", [this]
         {
            is_run_ = true;
            panel_.refresh();
         }).with({.tip = "Export the record from the sender, import it here"})}),
      })),
      is_run_ ? result(battle) : nodes::label(""),
   });
}

Node TransferPart::result(const BattleProject& battle) const
{
   try
   {
      std::optional<std::filesystem::path> sender = sender_.empty() ? std::nullopt
                                                                    : std::optional<std::filesystem::path>(sender_);
      SentRecord sent = record_previews::transfer(battle, values_.species(), values_.values(battle), sender);
      std::vector<std::vector<std::string>> rows;

      for (const auto& [role, value] : sent.made.record)
      {
         std::string from = contains(sent.rederived, role)     ? "re-derived"
                            : sent.made.received.contains(role) ? "the record"
                                                                : "receiver default";
         rows.push_back({role, record_previews::text_of(value), from});
      }

      return nodes::column({
         nodes::table({"Role", "Value", "From"}, rows).with({.key = "sent"}),
         nodes::label(message(sent.bytes, " transfer bytes; flags: ", listed(sent.made.flags()), "; re-derived: ",
                              listed(sent.rederived))),
      });
   }
   catch (const StudioError& error)
   {
      return nodes::label(error.what(), TextStyle::Error);
   }
}

void TransferPart::set_sender(const std::string& path)
{
   sender_ = path;
   panel_.refresh();
}

} // namespace jasper::battle_edits::views
