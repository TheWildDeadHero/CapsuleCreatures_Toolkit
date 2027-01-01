/// @file
/// See logic_read_part.h.
#include "battle_panels/logic/logic_read_part.h"

#include <algorithm>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/logic/effects_panel.h"
#include "battles/logic/logic_catalog.h"
#include "collections.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_refs.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kGlobal = "(global)";
constexpr const char* kCountTip =
   "Arguments: odds(n, m) runs user on target; a third names the battler it is by, a fourth the battler it is on";

} // namespace

LogicReadPart::LogicReadPart(EffectsPanel& panel) : panel_(panel)
{
}

Node LogicReadPart::node(const NameLists& names, const std::optional<Node>& target, const Insert& insert)
{
   return nodes::column({target, read_node(names, insert), call_node(insert)});
}

Node LogicReadPart::read_node(const NameLists& names, const Insert& insert)
{
   const ReadSubject& subject = at(logic_catalog::subjects(), subject_);
   std::vector<std::string> fields = mapped(*subject.fields, [](const auto& one)
   {
      return message(one.first, "  (", one.second.kind, ")");
   });
   std::vector<std::string> keys = mapped(*subject.fields, [](const auto& one) { return one.first; });
   field_ = std::min(field_, count_of(fields) - 1);
   const std::string& name = at(keys, field_);
   const std::string& list = subject.fields->at(name).argument;

   std::vector<std::string> choices = list.empty() ? std::vector<std::string>() : logic_catalog::arguments(names, list);
   argument_ = contains(choices, argument_) ? argument_ : choices.empty() ? "" : choices.front();

   std::string head = subject.name == kGlobal ? name : subject.name + "." + name;
   std::string text = list.empty() ? head
      : message(head, "(", argument_.empty() ? "" : effects::format_id(argument_), ")");
   return nodes::group("Values: read a subject's field", fields::row({
      nodes::choice_at("", mapped(logic_catalog::subjects(), [](const ReadSubject& one) { return one.name; }), subject_,
                       panel_.keeps(subject_)).with({.key = "subject"}),
      nodes::choice_at("", fields, field_, panel_.keeps(field_)).with({.key = "field"}),
      list.empty() ? std::nullopt
                   : std::optional(nodes::choice("", choices, argument_, panel_.keeps(argument_))
                                      .with({.key = "argument"})),
      nodes::label(text, TextStyle::Mono).with({.key = "read"}),
      nodes::button("Insert read", [insert, text] { insert(text, false); })
         .with({.tip = "Add this read to the expression"}),
      nodes::button("Replace by read", [insert, text] { insert(text, true); })
         .with({.tip = "Make this read the expression"}),
   }));
}

Node LogicReadPart::call_node(const Insert& insert)
{
   const FunctionChoice& now = at(logic_catalog::functions(), function_);
   count_ = std::clamp(count_, now.least, now.most);
   std::string text = logic_catalog::call(now.name, count_);
   return fields::group("Values: call a function", {
      fields::row({
         nodes::choice_at("", mapped(logic_catalog::functions(), [](const FunctionChoice& one)
         {
            return one.signature;
         }), function_, panel_.keeps(function_)).with({.key = "function"}),
         nodes::number("Arguments", count_, now.least, now.most, [this](int64_t count)
         {
            count_ = static_cast<int>(count);
            panel_.refresh();
         }).with({.tip = kCountTip, .enabled = now.most > now.least}),
         nodes::label(text, TextStyle::Mono).with({.key = "call"}),
         nodes::button("Insert call", [insert, text] { insert(text, false); })
            .with({.tip = "Add this call to the expression"}),
         nodes::button("Replace by call", [insert, text] { insert(text, true); })
            .with({.tip = "Make this call the expression"}),
      }),
      fields::note(message(now.signature, ": ", now.text)),
   });
}

} // namespace jasper::battle_edits::views
