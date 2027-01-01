/// @file
/// See declaration_form.h.
#include "pages/declaration_form.h"

#include <limits>

#include "text.h"

namespace jasper
{

namespace
{

using Declaration = ScriptProject::Declaration;
using Range = std::pair<int64_t, int64_t>;

constexpr const char* kFlag = "flag";
constexpr const char* kVariable = "var";

/// The highest end of a range: the engine's scripts count with signed 32-bit numbers.
constexpr int64_t kHighest = std::numeric_limits<int32_t>::max();

/// The types of variables, as a list shows them.
const std::vector<std::string> kTypes = {"u8", "u16", "u32"};

/// The highest value of a type that a range can name.
int64_t highest_of(const std::string& type)
{
   auto found = ScriptLanguage::kTypes.find(type);
   return found != ScriptLanguage::kTypes.end() ? found->second.highest : kHighest;
}

/// What happens at the ends of a range.
std::string end_note(const Declaration& wanted, const Range& range, bool wraps)
{
   bool is_whole = range == Range(0, highest_of(wanted.type)) && wanted.type != "u32";
   return wraps && is_whole ? "It starts again from the other end when it passes one."
                            : "It stops at the ends of its range.";
}

} // namespace

std::shared_ptr<Panel> declaration_form(const std::shared_ptr<Declaration>& wanted, const ScriptProject& project,
                                        const ScriptLanguage& language)
{
   const json::Object* machine = project.manifest().child("vm");
   bool wraps = machine != nullptr && machine->get("vars").is("wrap");

   return std::make_shared<FormPanel>([wanted, wraps, sources = project.sources(), lifetimes = language.lifetimes]
                                      (const FormPanel& panel)
   {
      // A control that changes one of the declaration's parts and shows the form again.
      auto setter = [&panel, wanted](auto part)
      {
         return [&panel, wanted, part](const auto& value)
         {
            part(*wanted, value);
            panel.refresh();
         };
      };

      bool is_variable = wanted->is_variable;
      Range whole = {0, highest_of(wanted->type)};
      Range range = wanted->range.value_or(whole);

      Node ends = nodes::row({
         nodes::number("From", range.first, 0, kHighest, setter([](Declaration& to, int64_t low)
         {
            to.range->first = low;
         })),
         nodes::number("To", range.second, 0, kHighest, setter([](Declaration& to, int64_t high)
         {
            to.range->second = high;
         })),
      });

      return nodes::column({
         nodes::choice("Kind", {kFlag, kVariable}, is_variable ? kVariable : kFlag,
                       setter([](Declaration& to, const std::string& kind) { to.is_variable = kind == kVariable; })),
         nodes::text("Name", wanted->name,
                     setter([](Declaration& to, const std::string& name) { to.name = trimmed(name); })),
         nodes::choice("In file", sources, wanted->source,
                       setter([](Declaration& to, const std::string& source) { to.source = source; })),
         nodes::choice("Lifetime", lifetimes, wanted->lifetime,
                       setter([](Declaration& to, const std::string& lifetime) { to.lifetime = lifetime; })),
         nodes::choice("Type", kTypes, wanted->type,
                       setter([](Declaration& to, const std::string& type) { to.type = type; }))
            .with({.enabled = is_variable}),
         nodes::check("Range", wanted->range.has_value(), setter([whole](Declaration& to, bool is_on)
         {
            to.range = is_on ? std::optional(whole) : std::nullopt;
         })).with({.enabled = is_variable}),
         ends.with({.enabled = is_variable && wanted->range.has_value()}),
         nodes::label("Permanent values are kept; daily ones clear at the start of a day; area ones when the player "
                      "leaves an outdoor area; map ones on every map change; session ones are never saved.",
                      TextStyle::Muted),
         is_variable ? std::optional(nodes::label(end_note(*wanted, range, wraps), TextStyle::Muted)) : std::nullopt,
      });
   });
}

} // namespace jasper
