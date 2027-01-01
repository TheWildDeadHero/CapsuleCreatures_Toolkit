/// @file
/// The Record panel: the bits a creature is stored in.
#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/record_previews.h"
#include "battle_panels/structure/record_values.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/entry_tools.h"
#include "battles/structure/record.h"
#include "battles/structure/record_transfer.h"
#include "battles/structure/role_scripts.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/record_layout.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int64_t kNewWidth = 8;
constexpr int kIdDigits = 2;
constexpr const char* kUnstored = "computed on read";
constexpr const char* kNote =
   "The creature record in order. Engine roles (grey) have fixed IDs; some let the layout choose their width. Custom "
   "roles are fields the engine stores and scripts read and write; their ID is 0x80 + their place among the custom "
   "roles. Untick Stored to compute a custom role on read from its derived or constant generation entry (no record "
   "bits; its ID after the stored ones).";
constexpr const char* kStoredTip =
   "Stored in the record; untick to compute it on read from its derived or constant generation entry (no record bits, "
   "not in the hash or the transfer)";

/// The ids of the tabs.
constexpr const char* kDefaultsTab = "defaults";
constexpr const char* kDerivedTab = "derived";
constexpr const char* kTransferTab = "transfer";

enum Column
{
   kIdColumn,
   kNameColumn,
   kKindColumn,
   kWidthColumn,
   kCountColumn,
   kRuleColumn,
   kDefaultColumn,
   kStoredColumn,
};

std::string rule_text(const RoleRow& row)
{
   if (!row.rule)
   {
      return row.is_custom ? "chosen" : "?";
   }

   switch (*row.rule)
   {
   case battles::CountRule::One:
      return "1";

   case battles::CountRule::Stat:
      return "stats";

   case battles::CountRule::Move:
      return "move slots";

   case battles::CountRule::Chosen:
   case battles::CountRule::Retired:
      break;
   }

   return "chosen";
}

/// The first bit of a role the record holds.
std::optional<int> offset_of(const RoleRow& row, const std::optional<battles::RecordLayout>& layout)
{
   if (!layout || !row.is_stored || !row.id)
   {
      return std::nullopt;
   }

   if (!row.is_custom)
   {
      return at(layout->offsets, *row.id);
   }

   int place = place_of_first(layout->custom, [&](const battles::CustomRole& one) { return one.name == row.name; });
   return place < 0 ? std::nullopt : std::optional(at(layout->custom, place).offset);
}

template <typename T>
std::string shown(const std::optional<T>& number)
{
   return number ? std::to_string(*number) : "";
}

Cells cells_of(const BattleProject& battle, const RoleRow& row, const std::optional<battles::RecordLayout>& layout)
{
   TextStyle style = row.is_custom ? TextStyle::Normal : TextStyle::Muted;
   std::string id = row.id ? hex_text(static_cast<uint32_t>(*row.id), kIdDigits) : "?";
   TableNode::Cell name = styled(row.name, style,
                                 row.is_required  ? "Every battle needs this role"
                                 : row.is_stored ? ""
                                                 : "Computed on read from its generation entry: no record bits");
   name.is_fixed = !row.is_custom;
   std::string width_tip = row.can_set_width ? message("1-", shown(row.max_width), " bits")
                           : row.is_custom   ? "" : "Fixed by the engine";
   return {
      styled(id, style),
      name,
      styled(row.kind(), style),
      fixed(shown(row.width), !row.can_set_width, width_tip),
      fixed(shown(row.count), !row.can_set_count,
            row.can_set_count ? message("1-", shown(row.max_count), " elements") : ""),
      {rule_text(row)},
      fixed(shown(row.usual), !row.is_custom),
      box(row.is_stored, !row.is_custom),
      {row.is_stored ? shown(row.bits()) : kUnstored},
      {row.is_stored ? shown(offset_of(row, layout)) : kUnstored},
      {record_transfer::text_of(battle, row)},
   };
}

/// The bytes a record takes, and what is wrong with the layout.
Node budget(const LayoutReport& report)
{
   bool is_over = std::any_of(report.budgets.begin(), report.budgets.end(),
                              [](const LayoutReport::Budget& one) { return one.used > one.most; });
   std::string budgets = names_joined(report.budgets, [](const LayoutReport::Budget& one)
   {
      return message(one.platform, " ", one.used, " / ", one.most);
   });
   std::vector<Node> parts = {
      fields::note_or_error("Record bytes per target: " + budgets, is_over).with({.key = "budget"}),
      fields::note(report.hash ? message("Layout hash ", record_transfer::hash_text(report.hash), " \u00b7 ",
                                         shown(report.bytes), " bytes (", shown(report.bits), " bits used)")
                               : "Layout hash: ? (the layout does not compile)"),
   };

   if (report.is_hash_changed())
   {
      parts.push_back(nodes::label(message("The layout hash differs from the saved file's (",
                                           record_transfer::hash_text(report.saved_hash),
                                           "): old saves won't load with this layout."), TextStyle::Error));
   }

   for (const std::string& problem : report.problems)
   {
      parts.push_back(nodes::label(problem, TextStyle::Error));
   }

   if (report.problem)
   {
      parts.push_back(nodes::label(*report.problem, TextStyle::Error));
   }

   return nodes::column(parts);
}

class RecordPanel : public BattlePanel
{
public:
   explicit RecordPanel(BattlePage& page)
      : BattlePanel(page, "record", "Record"), roles_(*this, "roles"), derived_(*this), transfer_(*this)
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<std::string> targets = battle.targets();
      int64_t most = record::max_party_size(targets);
      constexpr int kMostSlots = battles::layout_compiler::kMaxMoveSlots;
      Node shown = tab_ == kDefaultsTab   ? transfer_defaults_node(*this, battle)
                   : tab_ == kTransferTab ? transfer_.node(battle)
                                          : derived_.node(battle);
      return fields::page({
         fields::note(kNote),
         fields::row({
            nodes::number("Creatures per " + word("party"), record::party_size(battle), 1,
                          std::max(most, record::party_size(battle)), [this, targets](int64_t value)
            {
               edit("Party size", [&] { record::set_party_size(project(), value, targets); });
            }).with({.tip = message("At most ", most, " on ", join(targets, ", "))}),
            nodes::number("Move slots", record::move_slots(battle), 1, kMostSlots, [this](int64_t value)
            {
               edit("Move slots", [&] { record::set_move_slots(project(), value); });
            }).with({.tip = message("At most ", kMostSlots, " (the engine's)")}),
         }),
         budget(record_transfer::report(battle, targets)),
         table(battle),
         nodes::tabs({{kDefaultsTab, "Transfer defaults"}, {kDerivedTab, "Derived preview"},
                      {kTransferTab, "Transfer preview"}}, tab_, shown.with({.key = tab_}), keeps(tab_))
            .with({.key = "previews"}),
      });
   }

private:
   Node table(const BattleProject& battle)
   {
      std::vector<RoleRow> rows = record::rows(battle);
      std::optional<battles::RecordLayout> layout = record::compile(battle).layout;
      std::vector<std::string> free = record::free_roles(battle);
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row), column, trimmed(text));
      };
      actions.tick = [this, rows](int row, int, bool is_on) { store(at(rows, row), is_on); };
      actions.add_text = "Add engine role";
      actions.add = [this, free, count = count_of(rows)]
      {
         std::optional<int> now = roles_.picked(count);
         std::optional<int> after = now ? std::optional(*now + 1) : std::nullopt;
         ask_one("Add role", "Engine role", free, [this, after](const std::string& name)
         {
            edit("Add role", [&] { record::add_engine_role(project(), name, after); });
         });
      };
      actions.full = free.empty() ? std::optional<std::string>("The record has every engine role") : std::nullopt;
      actions.remove = [this, rows](int row) { remove(at(rows, row)); };
      actions.move = [this, rows](int row, int by)
      {
         edit("Move role", [&] { record::move(project(), at(rows, row).name, by); });
      };
      actions.more = [this](std::optional<int> row)
      {
         return std::vector<Node>{nodes::button("Add custom role", [this, row]
         {
            ask_name("Add custom role", "", [this, row](const std::string& name) { add_custom(name, row); },
                     "Lower-case name, e.g. met_level");
         })};
      };
      return roles_.node(
         {{.title = "ID"}, {.title = "Role", .is_text = true}, {.title = "Kind"}, {.title = "Width", .is_text = true},
          {.title = "Count", .is_text = true}, {.title = "Count from"}, {.title = "Default", .is_text = true},
          {.title = "Stored", .tip = kStoredTip}, {.title = "Bits"}, {.title = "Bit offset"},
          {.title = "Transfer keys"}},
         mapped(rows, [&](const RoleRow& row) { return cells_of(battle, row, layout); }), actions);
   }

   void change(const RoleRow& row, int column, const std::string& text)
   {
      if (column == kNameColumn)
      {
         rename(row.name, text);
         return;
      }

      std::string key = column == kWidthColumn ? record::kWidth : column == kCountColumn ? record::kCount
                                                                                         : record::kDefault;
      std::optional<int64_t> value = RecordValues::number_of(text);

      if (!value && !text.empty())
      {
         refuse(key + ": a whole number");
         return;
      }

      edit("Role " + key, [&]
      {
         record::set(project(), row.name, key, value ? json::Value(*value) : json::Value());
      });
   }

   void store(const RoleRow& row, bool is_stored)
   {
      if_scripts_allow(row.name, is_stored ? "Store" : "Unstore", first_moved(row, is_stored),
                       [this, name = row.name, is_stored]
      {
         edit("Role stored", [&] { record::set_stored(project(), name, is_stored); });
      });
   }

   void rename(const std::string& old, const std::string& name)
   {
      if (name.empty() || name == old)
      {
         refresh();
         return;
      }

      if_scripts_allow(old, "Rename", std::nullopt, [this, old, name]
      {
         edit("Rename role", [&] { record::rename(project(), old, name); });
      });
   }

   void remove(const RoleRow& row)
   {
      if_scripts_allow(row.name, "Remove", first_moved(row, false), [this, name = row.name]
      {
         edit("Remove role", [&] { record::remove(project(), name); });
      });
   }

   /// Scripts that name a role no longer compile when it goes, gets another name or another number, so this asks first.
   void if_scripts_allow(const std::string& name, const std::string& what, std::optional<int> first_moved,
                         const std::function<void()>& then)
   {
      std::vector<std::string> users = role_scripts::users(project(), name, first_moved);
      std::optional<std::string> question;

      if (!users.empty())
      {
         bool is_cut = users.size() > kShownUsers;
         users.resize(std::min(users.size(), kShownUsers));
         question = message("Field scripts use the role ", battles::quote(name), "; they will no longer compile:\n\n",
                            join(users, "\n"), is_cut ? "\n..." : "", "\n\n", what, " it anyway?");
      }

      ask_first(what + " role", question, what, then);
   }

   /// The first number that another role gets when this one goes or comes.
   std::optional<int> first_moved(const RoleRow& row, bool is_stored) const
   {
      if (!row.is_custom || !is_stored)
      {
         return row.is_custom ? row.id : std::nullopt;
      }

      int number = battles::RecordLayout::kFirstCustom;

      for (const RoleRow& one : record::rows(project()))
      {
         if (one.name == row.name)
         {
            break;
         }

         number += one.is_custom && one.is_stored ? 1 : 0;
      }

      return number;
   }

   void add_custom(const std::string& name, std::optional<int> after)
   {
      std::optional<int> place = after ? std::optional(*after + 1) : std::nullopt;

      if (edit("Add custom role", [&]
      {
         record::add_custom_role(project(), {.name = name, .width = kNewWidth, .at = place});
      }))
      {
         roles_.pick(place.value_or(0));
         refresh();
      }
   }

   RowPart roles_;
   DerivedPart derived_;
   TransferPart transfer_;
   std::string tab_ = kDerivedTab;
};

} // namespace

std::unique_ptr<BattlePanel> record_panel(BattlePage& page)
{
   return std::make_unique<RecordPanel>(page);
}

} // namespace jasper::battle_edits::views
