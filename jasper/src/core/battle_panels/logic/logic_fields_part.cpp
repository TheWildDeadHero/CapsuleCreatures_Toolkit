/// @file
/// See logic_fields_part.h.
#include "battle_panels/logic/logic_fields_part.h"

#include <algorithm>
#include <functional>

#include "battle_panels/fields.h"
#include "battle_panels/logic/effects_panel.h"
#include "battles/logic/logic_catalog.h"
#include "battles/logic/logic_check.h"
#include "battles/logic/logic_names.h"
#include "battles/logic/logic_parts.h"
#include "collections.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_refs.h"
#include "compilers/effects/effect_tree.h"
#include "numbers.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using Kind = StatementField::Kind;

constexpr size_t kHandlerSteps = 2;
constexpr float kRangeWidth = 24;
constexpr const char* kOn = "1";   ///< What a flag's text is when it is set.

const StatementField& when_field()
{
   static const StatementField kWhen = {.name = "when", .kind = Kind::Expression, .is_optional = true};
   return kWhen;
}

bool is_value(const StatementField& field)
{
   return field.kind == Kind::Expression || field.kind == Kind::Expressions;
}

std::optional<std::string> problem_of(const StatementField& field, const std::string& text)
{
   try
   {
      for (const std::string& one : field.kind == Kind::Expressions ? split(text, ',') : std::vector{text})
      {
         logic_parts::expression(one);
      }

      return std::nullopt;
   }
   catch (const DocumentError& error)
   {
      return error.what();
   }
}

} // namespace

LogicFieldsPart::LogicFieldsPart(EffectsPanel& panel) : panel_(panel), reads_(panel)
{
}

void LogicFieldsPart::forget()
{
   typed_.clear();
   into_.clear();
}

Node LogicFieldsPart::node(const BattleProject& battle, const json::Object* now)
{
   if (now == nullptr || !panel_.picked())
   {
      return fields::group(panel_.picked() ? "Block" : "Selected: nothing", nodes::Items(std::vector<Node>()));
   }

   NodePath path = *panel_.picked();
   bool is_handler = path.count() == kHandlerSteps;
   std::vector<StatementField> parts = !is_handler ? statement_fields::of(*now)
      : is_comment(*now) ? std::vector<StatementField>() : std::vector{when_field()};
   std::vector<std::string> values = mapped(kept(parts, is_value), [](const StatementField& one) { return one.name; });
   into_ = contains(values, into_) ? into_ : values.empty() ? "" : values.front();

   std::vector<std::string> words = values.empty() ? std::vector<std::string>() : logic_catalog::words(battle);
   NameLists names = logic_names::lists(battle);
   std::vector<Node> made = mapped(parts, [&](const StatementField& field)
   {
      return field_node({battle, *now, path, names, words}, field);
   });
   std::string title = is_handler ? "Handler: " + effects::handler_head(*now)
                                  : "Statement: " + now->text_or(effects::kStatement, "");
   Node selected = fields::group(title, made).with({.key = "selected"});

   if (into_.empty() || !panel_.is_editable())
   {
      return selected;
   }

   StatementField field = *std::ranges::find(parts, into_, &StatementField::name);
   return nodes::column({selected, reads_.node(names, target(values), [this, node = *now, path, field](
                                                  const std::string& text, bool replaces)
   {
      insert(node, path, field, text, replaces);
   })});
}

std::optional<Node> LogicFieldsPart::target(const std::vector<std::string>& values)
{
   return values.size() < kPairSize ? std::nullopt
                                    : std::optional(fields::choice("Into", values, into_, panel_.keeps(into_)));
}

Node LogicFieldsPart::field_node(const Shown& shown, const StatementField& field)
{
   std::string text = statement_fields::text_of(shown.node, field);
   auto take = [this, path = shown.path, field](const std::string& given) { set(path, field, given); };
   const std::vector<std::string>* list = shown.names.find(field.list);
   std::vector<std::string> offers = list != nullptr ? *list : std::vector<std::string>();
   Node made =
      is_value(field) ? value_node(shown, field, text)
      : field.kind == Kind::Flag
         ? nodes::check(field.name, !text.empty(), [take](bool is_on) { take(is_on ? kOn : ""); })
      : field.kind == Kind::Choice ? fields::choice(field.name, field.choices, text, take)
      : field.kind == Kind::Id && field.is_optional
         ? fields::optional_choice(field.name, offers, text.empty() ? std::nullopt : std::optional(text),
                                   [take](const std::optional<std::string>& given) { take(given.value_or("")); })
      : field.kind == Kind::Id ? fields::choice(field.name, offers, text, take)
      : field.kind == Kind::Subject || field.kind == Kind::Side
         ? nodes::text_or_pick(field.name, text, effects::battlers(), take)
         : nodes::text(field.name, text, take);
   return made.with({.key = "field " + field.name, .enabled = panel_.is_editable()});
}

Node LogicFieldsPart::value_node(const Shown& shown, const StatementField& field, const std::string& text)
{
   auto refused = typed_.find(field.name);
   std::string now = refused != typed_.end() ? refused->second : text;
   std::optional<std::string> problem = now == text ? std::nullopt : problem_of(field, now);
   bool has_range = field.kind == Kind::Expression && !trimmed(now).empty() && !problem;
   std::optional<Bounds> range = has_range
      ? logic_check::range(shown.battle, *panel_.tree(), shown.path.then(field.name), now) : std::nullopt;
   return nodes::row({
      fields::expression(field.name, now, [this, path = shown.path, field](const std::string& given)
      {
         set_value(path, field, given);
      }, {}, problem).with({.key = "value " + field.name, .fills = true}),
      nodes::label(range ? message("range ", range->low, "..", range->high) : "range: ?", TextStyle::Muted)
         .with({.width = kRangeWidth}),
   });
}

bool LogicFieldsPart::set(const NodePath& path, const StatementField& field, const std::string& text)
{
   return panel_.change("Edit " + field.name, [&](json::Object& tree) -> std::optional<NodePath>
   {
      statement_fields::set(tree, path, field, text);
      return std::nullopt;
   });
}

void LogicFieldsPart::set_value(const NodePath& path, const StatementField& field, const std::string& text)
{
   typed_.erase(field.name);

   if (!set(path, field, text))
   {
      typed_[field.name] = text;
      panel_.refresh();
   }
}

void LogicFieldsPart::insert(const json::Object& now, const NodePath& path, const StatementField& field,
                             const std::string& text, bool replaces)
{
   auto refused = typed_.find(field.name);
   std::string before = replaces ? "" : trimmed(refused != typed_.end() ? refused->second
                                                                        : statement_fields::text_of(now, field));
   set_value(path, field, before.empty() ? text : before + " " + text);
}

} // namespace jasper::battle_edits::views
