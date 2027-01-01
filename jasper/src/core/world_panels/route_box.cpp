/// @file
/// See route_box.h.
#include "world_panels/route_box.h"

#include "scripts/route_words.h"
#include "text.h"
#include "world_edits/object_checks.h"

namespace jasper
{

namespace
{

/// The text's height in lines.
constexpr float kHeight = 7;

} // namespace

RouteBox::RouteBox(const std::string& key, std::function<void()> refresh)
   : key_(key),
     refresh_(std::move(refresh))
{
}

void RouteBox::take(const json::Value& route)
{
   json::Object given = route.object() != nullptr ? *route.object() : json::Object();
   stored_ = route;
   text_ = join(given.texts("steps"), "\n");
   repeats_ = given.get("repeat") != json::Value(false);
   skips_ = given.get("skip") == json::Value(true);
}

Node RouteBox::view(const json::Value& route, const std::string& place,
                    const std::optional<std::vector<std::string>>& flags,
                    std::function<void(const object_edits::Route&)> apply)
{
   if (place != place_ || route != stored_)
   {
      place_ = place;
      take(route);
   }

   std::optional<std::string> problem =
      object_checks::route_error(object_checks::steps(text_), repeats_, skips_, flags ? &*flags : nullptr);

   CodeNode code;
   code.text = text_;
   code.color = route_words::colors;
   code.commit = [this](const std::string& text)
   {
      text_ = text;
      refresh_();
   };
   code.complete = [known = flags.value_or(std::vector<std::string>())](const std::string& line_start)
   {
      return route_words::next_words(line_start, known);
   };
   code.help = [](const std::string&, const std::string& word)
   {
      const route_words::Step* step = route_words::find(word);
      return step != nullptr ? std::optional(step->help) : std::nullopt;
   };

   auto store = [this, apply = std::move(apply)]
   {
      apply({object_checks::steps(text_), repeats_, skips_});
   };

   return nodes::column({
      Node{std::move(code)}.with({.key = key_, .tip = "One step per line, such as: left 2, wait 30, right 2",
                                  .height = kHeight}),
      nodes::row({
         nodes::check("Repeat", repeats_, [this](bool is_on)
         {
            repeats_ = is_on;
            refresh_();
         }),
         nodes::check("Skip blocked steps", skips_, [this](bool is_on)
         {
            skips_ = is_on;
            refresh_();
         }),
         nodes::button("Apply route", std::move(store)).with({.key = "apply " + key_, .enabled = !problem}),
      }),
      nodes::label(problem.value_or("The steps compile."), problem ? TextStyle::Error : TextStyle::Muted),
   });
}

} // namespace jasper
