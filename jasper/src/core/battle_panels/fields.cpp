/// @file
/// See fields.h.
#include "battle_panels/fields.h"

#include <algorithm>
#include <utility>

#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::views::fields
{

namespace
{

/// How wide a line of controls gets, in characters, and the room each kind takes beside its texts.
constexpr float kLine = 84;
constexpr float kTextRoom = 24;
constexpr float kNumberRoom = 14;
constexpr float kMenuRoom = 6;
constexpr float kButtonRoom = 5;
constexpr float kLongestChoice = 26;

/// Most and fewest lines a list of check boxes shows.
constexpr int kMostTicks = 7;
constexpr float kTickLines = 1.4f;

float length_of(const std::string& text)
{
   return static_cast<float>(character_count(text));
}

/// The room a control takes, in characters.
float width_of(const Node& node)
{
   if (node.width > 0)
   {
      return node.width;
   }

   if (const LabelNode* label = std::get_if<LabelNode>(&node.kind))
   {
      return length_of(label->text);
   }

   if (const ButtonNode* button = std::get_if<ButtonNode>(&node.kind))
   {
      return length_of(button->label) + kButtonRoom;
   }

   if (const MenuButtonNode* button = std::get_if<MenuButtonNode>(&node.kind))
   {
      return length_of(button->label) + kMenuRoom;
   }

   if (const CheckNode* check = std::get_if<CheckNode>(&node.kind))
   {
      return length_of(check->label) + kButtonRoom;
   }

   if (const TextFieldNode* field = std::get_if<TextFieldNode>(&node.kind))
   {
      return length_of(field->label) + kTextRoom;
   }

   if (const NumberFieldNode* field = std::get_if<NumberFieldNode>(&node.kind))
   {
      return length_of(field->label) + kNumberRoom;
   }

   if (const ChoiceNode* choice = std::get_if<ChoiceNode>(&node.kind))
   {
      float longest = 0;

      for (const std::string& option : choice->options)
      {
         longest = std::max(longest, length_of(option));
      }

      return length_of(choice->label) + std::min(longest, kLongestChoice) + kMenuRoom;
   }

   return kLine;
}

} // namespace

Node note(const std::string& text)
{
   return nodes::label(text, TextStyle::Muted);
}

Node verdict(const std::optional<std::string>& problem, const std::string& fine)
{
   return nodes::label(problem.value_or(fine), problem ? TextStyle::Error : TextStyle::Muted);
}

std::string shown(const json::Value& value)
{
   return value.is_null() ? "" : battles::shown(value);
}

std::optional<int64_t> typed(const std::string& text)
{
   constexpr int kDecimal = 10;
   return whole_number(trimmed(text), kDecimal);
}

Node text(const std::string& label, const json::Value& value,
          const std::function<void(const std::optional<std::string>&)>& set)
{
   return nodes::text(label, shown(value), [set](const std::string& given)
   {
      set(trimmed(given).empty() ? std::nullopt : std::optional(given));
   });
}

Node expression(const std::string& label, const json::Value& value, const std::function<void(const std::string&)>& set,
                const std::vector<std::string>& words, const std::optional<std::string>& problem)
{
   Node field = nodes::text(label, shown(value), [set](const std::string& given) { set(trimmed(given)); })
                   .with({.tip = words.empty() ? "" : message("Names: ", join(words, ", "))});
   return problem ? nodes::column({field, verdict(problem)}) : field;
}

Node optional_number(const std::string& label, const std::optional<int64_t>& value, const OptionalNumber& limits,
                     const std::function<void(const std::optional<int64_t>&)>& set)
{
   std::string tip = message(limits.least, " to ", limits.most, "; empty: ",
                             limits.usual.empty() ? "none" : limits.usual);
   return nodes::text(label, value ? std::to_string(*value) : "", [set, limits](const std::string& given)
   {
      if (trimmed(given).empty())
      {
         set(std::nullopt);
      }
      else if (std::optional<int64_t> number = typed(given))
      {
         set(std::clamp(*number, limits.least, limits.most));
      }
   }).with({.tip = tip, .width = length_of(label) + kNumberRoom});
}

Node choice(const std::string& label, std::vector<std::string> names, const std::optional<std::string>& value,
            const std::function<void(const std::string&)>& set)
{
   if (value && !contains(names, *value))
   {
      names.push_back(*value);
   }

   int chosen = value ? index_of(names, *value) : -1;
   return nodes::choice_at(label, names, chosen, [names, set](int index)
   {
      if (index >= 0)
      {
         set(at(names, index));
      }
   });
}

Node optional_choice(const std::string& label, const std::vector<std::string>& names,
                     const std::optional<std::string>& value,
                     const std::function<void(const std::optional<std::string>&)>& set, const std::string& none)
{
   std::vector<std::string> all = {none};
   append(all, names);
   return choice(label, all, value.value_or(none), [set, none](const std::string& given)
   {
      set(given == none ? std::nullopt : std::optional(given));
   });
}

Node ticks(const std::string& label, const std::vector<std::string>& names, const std::vector<std::string>& ticked,
           const std::function<void(const std::vector<std::string>&)>& set)
{
   std::vector<std::string> all = names;
   append(all, ticked);
   all = distinct(all);

   ListNode list = {.entries = {}, .selected = "", .select = {}, .activate = {}, .tick = {}};
   list.entries = mapped(all, [&](const std::string& name)
   {
      return ListEntry{.id = name, .text = name, .ticked = contains(ticked, name)};
   });
   list.tick = [all, ticked, set](const std::string& name, bool is_on)
   {
      set(kept(all, [&](const std::string& one) { return one == name ? is_on : contains(ticked, one); }));
   };
   float lines = static_cast<float>(std::clamp(count_of(all), 1, kMostTicks)) * kTickLines;
   return nodes::column({nodes::label(label), Node{std::move(list)}.with({.key = label, .height = lines})});
}

Node names(const std::string& label, const std::vector<std::string>& value,
           const std::function<void(const std::vector<std::string>&)>& set)
{
   return nodes::text(label, join(value, ", "), [set](const std::string& text) { set(asked::names(text)); });
}

Node row(const nodes::Items& items)
{
   std::vector<Node> lines;
   std::vector<Node> line;
   float taken = 0;

   for (const Node& item : items.nodes)
   {
      float width = width_of(item);

      if (!line.empty() && taken + width > kLine)
      {
         lines.push_back(nodes::row(std::exchange(line, {})));
         taken = 0;
      }

      line.push_back(item);
      taken += width;
   }

   if (lines.empty())
   {
      return nodes::row(std::move(line));
   }

   lines.push_back(nodes::row(std::move(line)));
   return nodes::column(std::move(lines));
}

Node group(const std::string& title, nodes::Items items)
{
   return nodes::group(title, nodes::column(std::move(items))).with({.key = title});
}

Node page(nodes::Items items)
{
   return nodes::scroll(nodes::column(std::move(items))).with({.fills = true});
}

Node note_or_error(const std::string& text, bool is_wrong)
{
   return nodes::label(text, is_wrong ? TextStyle::Error : TextStyle::Muted);
}

} // namespace jasper::battle_edits::views::fields
