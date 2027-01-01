/// @file
/// See json_part.h.
#include "battle_panels/json_part.h"

#include "battle_panels/fields.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr float kLines = 24;

} // namespace

JsonPart::JsonPart(BattlePanel& panel) : panel_(panel)
{
}

Node JsonPart::node(const std::string& what, const json::Value& value,
                    const std::function<void(const json::Value&)>& set)
{
   std::string now = json::format(value);

   if (what != what_ || now != file_text_)
   {
      what_ = what;
      file_text_ = now;
      typed_ = now;
      problem_.reset();
   }

   Node text = nodes::lines(typed_, [this](const std::string& given) { typed_ = given; })
                  .with({.key = "json " + what, .height = kLines});
   Node apply = nodes::button("Apply", [this, set]
   {
      json::Value parsed;

      try
      {
         parsed = json::parse(typed_);
         problem_.reset();
      }
      catch (const StudioError& error)
      {
         problem_ = message("JSON error: ", error.what());
         panel_.refresh();
         return;
      }

      set(parsed);
   }).with({.key = "apply json", .tip = "Puts the text into the battle data"});
   return nodes::column({text, problem_ ? std::optional(fields::verdict(problem_)) : std::nullopt,
                         nodes::row({apply})});
}

} // namespace jasper::battle_edits::views
