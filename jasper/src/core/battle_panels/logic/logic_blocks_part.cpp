/// @file
/// See logic_blocks_part.h.
#include "battle_panels/logic/logic_blocks_part.h"

#include <algorithm>
#include <functional>

#include "battle_panels/fields.h"
#include "battle_panels/logic/effects_panel.h"
#include "battles/logic/logic_parts.h"
#include "battles/logic/logic_tree.h"
#include "battles/logic/statement_fields.h"
#include "collections.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_tree.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

/// The steps of a handler's path: "handlers" and its place. A statement's path is longer.
constexpr size_t kHandlerSteps = 2;

constexpr const char* kEmpty = "(empty)";
constexpr const char* kGroupMark = "group ";
constexpr const char* kUnknown = "(unknown)";

std::vector<ListEntry> block_entries(const NodePath& path, const json::Array* body);

ListEntry statement_entry(const NodePath& path, const json::Object& statement)
{
   ListEntry entry = {.id = path.text(), .text = effects::statement_head(statement),
                      .style = is_comment(statement) ? TextStyle::Muted : TextStyle::Normal};
   bool is_first = true;

   for (const std::string& key : statement_fields::blocks_of(statement))
   {
      NodePath at = path.then(key);
      const json::Array* body = statement.array(key);

      if (is_first)
      {
         append(entry.entries, block_entries(at, body));
      }
      else if (body != nullptr)
      {
         entry.entries.push_back({.id = at.text(), .text = key,
                                  .entries = body->empty() ? std::vector<ListEntry>() : block_entries(at, body)});
      }

      is_first = false;
   }

   return entry;
}

std::vector<ListEntry> block_entries(const NodePath& path, const json::Array* body)
{
   if (body == nullptr || body->empty())
   {
      return {{.id = path.text(), .text = kEmpty, .style = TextStyle::Muted}};
   }

   std::vector<ListEntry> entries;

   for (size_t i = 0; i < body->size(); i++)
   {
      NodePath at = path.then(static_cast<int>(i));
      const json::Object* statement = (*body)[i].object();
      entries.push_back(statement != nullptr
         ? statement_entry(at, *statement) : ListEntry{.id = at.text(), .text = kUnknown, .style = TextStyle::Error});
   }

   return entries;
}

ListEntry handler_entry(const NodePath& path, const json::Object& handler)
{
   if (is_comment(handler))
   {
      return {.id = path.text(), .text = effects::handler_head(handler), .style = TextStyle::Muted};
   }

   return {.id = path.text(), .text = effects::handler_head(handler), .style = TextStyle::Heading,
           .entries = block_entries(path.then(kBody), handler.array(kBody))};
}

std::string id_of(const StatementTemplate& one)
{
   return one.group + "/" + one.label;
}

} // namespace

LogicBlocksPart::LogicBlocksPart(EffectsPanel& panel) : panel_(panel), fields_(panel)
{
}

void LogicBlocksPart::forget()
{
   fields_.forget();
}

Node LogicBlocksPart::node(const BattleProject& battle)
{
   templates_ = statement_palette::all(battle);
   const std::optional<NodePath>& picked = panel_.picked();
   const json::Object* now = picked && panel_.tree() != nullptr
      ? logic_tree::node_at(*panel_.tree(), *picked).object() : nullptr;
   bool is_statement = now != nullptr && now->contains(effects::kStatement) && picked->count() > kHandlerSteps;
   return nodes::split(false, {
      nodes::split(true, {statements(is_statement), palette()}),
      nodes::scroll(fields_.node(battle, now)),
   });
}

Node LogicBlocksPart::statements(bool is_statement)
{
   std::vector<ListEntry> entries;

   for (const json::Object* one : panel_.tree() != nullptr ? panel_.tree()->objects(kHandlers)
                                                           : std::vector<const json::Object*>())
   {
      entries.push_back(handler_entry({kHandlers, count_of(entries)}, *one));
   }

   ListNode list = {.entries = std::move(entries), .selected = panel_.picked() ? panel_.picked()->text() : "",
                    .select = [this](const std::string& id) { panel_.select(NodePath::of(id)); },
                    .activate = {}, .tick = {}};

   if (panel_.is_editable())
   {
      list.drop = [this](const std::string& id, const std::string& onto, bool is_before) { drop(id, onto, is_before); };
   }

   auto button = [&](const std::string& label, std::function<void()> click)
   {
      return nodes::button(label, std::move(click)).with({.key = "statement " + label,
                                                          .enabled = panel_.is_editable() && is_statement});
   };
   return nodes::column({
      Node{.kind = std::move(list), .key = "statements", .fills = true},
      nodes::row({button("Up", [this] { move(-1); }), button("Down", [this] { move(1); }),
                  button("Delete", [this] { remove(); })}),
   });
}

Node LogicBlocksPart::palette()
{
   std::vector<ListEntry> groups;

   for (const StatementTemplate& one : templates_)
   {
      if (groups.empty() || groups.back().text != one.group)
      {
         groups.push_back({.id = kGroupMark + one.group, .text = one.group, .style = TextStyle::Heading});
      }

      groups.back().entries.push_back({.id = id_of(one), .text = one.label,
                                       .style = one.text ? TextStyle::Normal : TextStyle::Muted,
                                       .tip = one.text.value_or("the battle has no name for it yet")});
   }

   ListNode list = {.entries = std::move(groups), .selected = template_, .select = panel_.keeps(template_),
                    .activate = [this](const std::string& id) { insert(id); }, .tick = {}};
   return nodes::column({
      nodes::label("Insert", TextStyle::Heading),
      Node{.kind = std::move(list), .key = "palette", .is_enabled = panel_.is_editable(), .fills = true},
      nodes::button("Insert", [this] { insert(template_); })
         .with({.key = "insert statement",
                .tip = "Insert the palette's statement after the selected row (or into the selected block)",
                .enabled = panel_.is_editable()}),
   });
}

void LogicBlocksPart::insert(const std::string& id)
{
   template_ = id;
   auto chosen = std::ranges::find(templates_, id, id_of);
   std::optional<Place> place = target();

   if (chosen == templates_.end() || !chosen->text || !place)
   {
      panel_.report("Insert: pick a statement of the list and a place in the logic");
      return;
   }

   std::string text = *chosen->text;
   panel_.change("Insert statement", [&](json::Object& tree)
   {
      const auto& [block, index] = *place;
      return block.then(logic_tree::insert(tree, block, index, logic_parts::statement(text)));
   });
}

std::optional<LogicBlocksPart::Place> LogicBlocksPart::target() const
{
   if (!panel_.picked() || panel_.tree() == nullptr)
   {
      return std::nullopt;
   }

   const NodePath& path = *panel_.picked();

   if (logic_tree::node_at(*panel_.tree(), path).array() != nullptr)
   {
      return Place(path, std::nullopt);
   }

   return path.count() > kHandlerSteps ? Place(path.parent(), *path.place() + 1)
                                       : Place(path.then(kBody), std::nullopt);
}

void LogicBlocksPart::move(int by)
{
   if (!panel_.picked())
   {
      return;
   }

   NodePath path = *panel_.picked();
   panel_.change("Move statement", [&](json::Object& tree) -> std::optional<NodePath>
   {
      return logic_tree::move(tree, path, by) ? std::optional(path.parent().then(*path.place() + by)) : std::nullopt;
   });
}

void LogicBlocksPart::remove()
{
   if (!panel_.picked())
   {
      return;
   }

   NodePath path = *panel_.picked();
   panel_.change("Delete statement", [&](json::Object& tree)
   {
      logic_tree::remove(tree, path);
      int left = count_of(*logic_tree::node_at(tree, path.parent()).array());
      return left == 0 ? path.first(kHandlerSteps) : path.parent().then(std::min(*path.place(), left - 1));
   });
}

void LogicBlocksPart::drop(const std::string& id, const std::string& onto, bool is_before)
{
   NodePath path = NodePath::of(id);
   NodePath place = NodePath::of(onto);

   if (path.count() <= kHandlerSteps || path.place() == nullptr)
   {
      return;
   }

   bool is_statement = place.count() > kHandlerSteps && place.place() != nullptr;
   const json::Object* node = logic_tree::node_at(*panel_.tree(), place).object();
   bool has_blocks = !is_statement || (node != nullptr && !statement_fields::blocks_of(*node).empty());
   Place target = is_statement && is_before ? Place(place.parent(), *place.place())
      : !has_blocks ? Place(place.parent(), *place.place() + 1)
      : Place(block_of(place), is_before ? std::optional(0) : std::nullopt);
   panel_.change("Move statement", [&](json::Object& tree)
   {
      return logic_tree::move_to(tree, path, target.first, target.second);
   });
}

NodePath LogicBlocksPart::block_of(const NodePath& path) const
{
   const json::Object* node = logic_tree::node_at(*panel_.tree(), path).object();

   if (node == nullptr)
   {
      return path;
   }

   return path.then(path.count() > kHandlerSteps ? statement_fields::blocks_of(*node).front() : kBody);
}

} // namespace jasper::battle_edits::views
