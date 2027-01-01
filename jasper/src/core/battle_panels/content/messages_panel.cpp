/// @file
/// The Messages panel: what the battle says.
#include <algorithm>
#include <memory>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battles/structure/messages.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int kKeyColumn = 1;
constexpr int kTextColumn = 4;
constexpr const char* kAbsent = "-";
constexpr const char* kNote =
   "The engine says its required messages; an optional one is said only where the data names it (add it to give its "
   "text). A message of the battle's own (a lower-case key) comes after the engine's: effect logic says it (say KEY), "
   "tiers and condition texts name it. Type a text to set it; type a key of the battle's own to rename it (its uses "
   "follow).";

Cells cells_of(const BattleProject& battle, const MessageRow& row)
{
   TextStyle style = row.text ? TextStyle::Normal : TextStyle::Muted;
   std::optional<std::string> problem = row.text ? messages::text_problem(battle, row.key, *row.text) : std::nullopt;
   std::string takes = join(mapped(row.arguments, [](const std::string& one) { return message("{", one, "}"); }), " ");
   return {
      {.text = row.id ? std::to_string(*row.id) : kAbsent, .style = style},
      {.text = row.key, .style = style, .is_fixed = row.kind != messages::kGame},
      {.text = row.kind, .style = style},
      {.text = takes, .style = style},
      {.text = row.text.value_or(kAbsent), .style = style, .is_fixed = !row.text},
      styled(problem.value_or(""), TextStyle::Error, problem.value_or("")),
   };
}

std::string uses_of(const BattleProject& battle, const MessageRow& row)
{
   std::string said = row.kind == messages::kRequired   ? "the engine says it"
                      : row.kind == messages::kOptional ? "the engine says it where the data names it"
                                                        : "a message of the battle's own";

   try
   {
      std::vector<std::string> users = messages::users(battle, row.key);
      return message(row.key, " (", said, ") is named by: ",
                     users.empty() ? "nothing in the data or logic" : join(users, ", "));
   }
   catch (const StudioError& error)
   {
      return message(row.key, ": ", error.what());
   }
}

class MessagesPanel : public ContentPanel
{
public:
   explicit MessagesPanel(BattlePage& page) : ContentPanel(page, "messages", "Messages")
   {
   }

   bool pick(const std::string& key) override
   {
      selected_ = key;
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<MessageRow> rows = messages::rows(battle);
      int own = count_of(kept(rows, [](const MessageRow& one) { return one.kind == messages::kGame; }));
      int most = messages::most();
      int place = place_of_first(rows, [&](const MessageRow& one) { return one.key == selected_; });
      place = std::max(0, place);
      const MessageRow* now = rows.empty() ? nullptr : &at(rows, place);

      TableNode table = {};
      table.columns = {{.title = "Id"}, {.title = "Key", .is_text = true}, {.title = "Kind"}, {.title = "Takes"},
                       {.title = "Text", .is_text = true}, {.title = "Engine says"}};
      table.rows = mapped(rows, [&](const MessageRow& row) { return cells_of(battle, row); });
      table.selected = now != nullptr ? place : -1;
      table.select = [this, rows](int row)
      {
         selected_ = at(rows, row).key;
         refresh();
      };
      table.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row), column, text);
      };
      return nodes::column({
         fields::note(kNote),
         nodes::label(message(own, " of at most ", most, " messages of the battle's own"),
                      own <= most ? TextStyle::Muted : TextStyle::Error),
         Node{std::move(table)}.with({.key = "messages", .fills = true}),
         buttons(battle, now),
         now != nullptr ? std::optional(fields::note(uses_of(battle, *now))) : std::nullopt,
      }).with({.fills = true});
   }

private:
   void show(const std::string& key)
   {
      selected_ = key;
      refresh();
   }

   void change(const MessageRow& row, int column, const std::string& text)
   {
      std::string key = trimmed(text);

      if (column == kTextColumn && text != row.text)
      {
         edit("Set message", [&] { messages::set_text(project(), row.key, text); });
      }
      else if (column == kKeyColumn && !key.empty() && key != row.key)
      {
         rename(row.key, key);
      }
   }

   void rename(const std::string& old, const std::string& name)
   {
      if (edit("Rename message", [&] { messages::rename(project(), old, name); }))
      {
         show(name);
      }
   }

   void add(const std::string& key)
   {
      if (edit("Add message", [&] { messages::add(project(), key); }))
      {
         show(key);
      }
   }

   Node buttons(const BattleProject& battle, const MessageRow* now)
   {
      std::string key = now != nullptr ? now->key : "";
      bool is_given = now != nullptr && now->is_given;
      return fields::row({
         nodes::button("Add message", [this]
         {
            ask_name("Add message", "", [this](const std::string& name) { add(name); },
                     "Key (a lower-case identifier)");
         }).with({.tip = "Declare a message of the battle's own (a lower-case key; the next message id)"}),
         nodes::button("Add optional", [this]
         {
            ask_one("Add message", "Message", messages::absent(project()),
                    [this](const std::string& name) { add(name); });
         }).with({.tip = "Give an optional engine message its text", .enabled = !messages::absent(battle).empty()}),
         nodes::button("Remove", [this, key]
         {
            edit("Remove message", [&] { messages::remove(project(), key); });
         }).with({.tip = "Remove the selected message (not a required one, nor one still named)",
                  .enabled = is_given && now->kind != messages::kRequired}),
         nodes::button("Rename", [this, key]
         {
            ask_name("Rename message", key, [this, key](const std::string& name) { rename(key, name); }, "New key");
         }).with({.tip = "Rename the selected message of the battle's own; its uses follow",
                  .enabled = is_given && now->kind == messages::kGame}),
      });
   }

   std::string selected_;
};

} // namespace

std::unique_ptr<BattlePanel> messages_panel(BattlePage& page)
{
   return std::make_unique<MessagesPanel>(page);
}

} // namespace jasper::battle_edits::views
