/// @file
/// See texts_part.h.
#include "battle_panels/texts_part.h"

#include <algorithm>

#include "battle_panels/fields.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kText = "text";
constexpr const char* kMessageKind = "engine message";
constexpr const char* kMessageKey = "message";   ///< What an engine message is kept under.
constexpr const char* kNewText = "{user}";
constexpr const char* kOther = "(another name)";
constexpr int kKindColumn = 1;

Cells cells_of(const TextsPart::Slot& slot, const TextsActions& actions)
{
   const auto& [name, value] = slot;
   const std::string* text = value.text();
   bool is_message = value.object() != nullptr;
   std::optional<std::string> problem = text != nullptr ? actions.problem(*text) : std::nullopt;
   std::string content = is_message        ? value.object()->text_or(kMessageKey, "")
                         : text != nullptr ? *text
                                           : "";
   std::string state = value.is_null() ? fields::kNone : is_message ? kMessageKind : "fine";
   return {
      {name},
      fixed(is_message ? kMessageKind : kText, actions.is_fixed),
      fixed(content, is_message),
      styled(problem.value_or(state), problem ? TextStyle::Error : TextStyle::Muted, problem.value_or("")),
   };
}

} // namespace

TextsPart::TextsPart(BattlePanel& panel, const std::string& key) : panel_(panel), rows_(panel, key)
{
}

Node TextsPart::node(const std::vector<Slot>& texts, const TextsActions& actions)
{
   RowActions rows;
   rows.commit = [this, texts, actions](int row, int column, const std::string& text)
   {
      change(at(texts, row), column, text, actions);
   };
   rows.add_text = "Add text";
   rows.remove = [texts, actions](int row) { actions.set(at(texts, row).first, std::nullopt, false); };
   rows.more = [this, texts, actions](std::optional<int> row) -> std::vector<Node>
   {
      if (!row || at(texts, *row).second.object() == nullptr || actions.messages.empty())
      {
         return {};
      }

      return {nodes::button("Message", [this, actions, slot = at(texts, *row).first]
      {
         panel_.ask_one("Engine message", "Message", actions.messages,
                        [actions, slot](const std::string& name) { actions.set(slot, name, true); });
      })};
   };

   if (!actions.is_fixed)
   {
      rows.add = [this, texts, actions] { add(texts, actions); };
   }

   return rows_.node({{.title = "Slot"},
                      {.title = "Kind", .options = {kText, kMessageKind}},
                      {.title = "Text", .is_text = true},
                      {.title = "Check"}},
                     mapped(texts, [&](const Slot& slot) { return cells_of(slot, actions); }), rows);
}

void TextsPart::change(const Slot& slot, int column, const std::string& text, const TextsActions& actions) const
{
   const auto& [name, now] = slot;
   bool is_message = now.object() != nullptr;

   if (column != kKindColumn)
   {
      actions.set(name, trimmed(text).empty() ? std::nullopt : std::optional(text), false);
   }
   else if (text == kMessageKind && !is_message)
   {
      if (actions.messages.empty())
      {
         panel_.report("The battle data gives no engine message.");
         return;
      }

      actions.set(name, actions.messages.front(), true);
   }
   else if (text == kText && is_message)
   {
      actions.set(name, kNewText, false);
   }
}

void TextsPart::add(const std::vector<Slot>& texts, const TextsActions& actions) const
{
   std::vector<std::string> free = without(actions.offers, mapped(texts, &Slot::first));
   free.emplace_back(kOther);
   panel_.ask_one("Add text", "Slot", free, [this, actions](const std::string& slot)
   {
      if (slot == kOther)
      {
         panel_.ask_name("Add text", "", [actions](const std::string& name) { actions.set(name, kNewText, false); },
                         "Slot");
      }
      else
      {
         actions.set(slot, kNewText, false);
      }
   });
}

} // namespace jasper::battle_edits::views
