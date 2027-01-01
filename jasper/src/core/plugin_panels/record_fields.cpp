/// @file
/// See record_fields.h.
#include "plugin_panels/record_fields.h"

#include <cmath>

#include "collections.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::record_fields
{

namespace
{

constexpr const char* kNoReference = "(none)";

/// The finest step of a decimal, as one part of 1: three decimals.
constexpr double kFineness = 1000;
constexpr float kTextWidth = 30;
constexpr float kJsonWidth = 50;

/// What a decimal's field was given: a whole number where it is one.
json::Value decimal_of(const std::string& text)
{
   std::optional<double> given = written_decimal(trimmed(text));

   if (!given)
   {
      throw DocumentError("not a number: " + text);
   }

   double value = std::round(*given * kFineness) / kFineness;
   bool is_whole = value == std::floor(value) && std::abs(value) < static_cast<double>(INT64_MAX);
   return is_whole ? json::Value(static_cast<int64_t>(value)) : json::Value(value);
}

json::Value json_of(const std::string& text)
{
   try
   {
      return trimmed(text).empty() ? json::Value() : json::parse(text);
   }
   catch (const JsonError& e)
   {
      throw DocumentError(e.what());
   }
}

std::string text_of(const json::Value& value)
{
   return value.text() != nullptr ? *value.text() : "";
}

Node control(const std::string& key, const ConnectorField& field, const json::Value& value, const Names& names,
             const Setter& set)
{
   std::string label = field.title().empty() ? key : field.title();
   std::string type = field.type();

   if (type == "integer")
   {
      return nodes::number(label, value.whole().value_or(0), static_cast<int64_t>(field.lowest()),
                           static_cast<int64_t>(field.highest()),
                           [set, key](int64_t given) { set(key, [given] { return json::Value(given); }); });
   }

   if (type == "number")
   {
      return nodes::text(label, value.is_null() ? "" : json::words(value), [set, key](const std::string& given)
      {
         set(key, [given] { return decimal_of(given); });
      }).with({.width = kTextWidth});
   }

   if (type == "boolean")
   {
      return nodes::check(label, value.flag() != nullptr && *value.flag(),
                          [set, key](bool is_on) { set(key, [is_on] { return json::Value(is_on); }); });
   }

   if (type == "choice")
   {
      return nodes::choice(label, field.choices(), text_of(value),
                           [set, key](const std::string& name) { set(key, [name] { return json::Value(name); }); });
   }

   if (type == "ref")
   {
      // A name the game does not have yet is allowed; the check says so.
      std::vector<std::string> known = {kNoReference};
      append(known, names(field.kind()));
      return nodes::text_or_pick(label, value.text() != nullptr ? *value.text() : kNoReference, known,
                                 [set, key](const std::string& name)
      {
         bool is_none = name.empty() || name == kNoReference;
         set(key, [name, is_none] { return is_none ? json::Value() : json::Value(name); });
      });
   }

   if (type == "text")
   {
      return nodes::text(label, text_of(value), [set, key](const std::string& given)
      {
         set(key, [given] { return json::Value(given); });
      }).with({.width = kTextWidth});
   }

   // Lists, nested blocks and types that are not known yet.
   return nodes::text(label + " (JSON)", json::format_flat(value), [set, key](const std::string& given)
   {
      set(key, [given] { return json_of(given); });
   }).with({.width = kJsonWidth});
}

} // namespace

Node view(const ConnectorField& schema, const json::Object& block, bool can_edit, const Names& names,
          const Setter& set)
{
   std::vector<Node> controls;

   for (const auto& [key, field] : schema.fields())
   {
      std::string usual = field.has_default() ? message(" (default: ", json::format_flat(field.missing()), ")") : "";
      controls.push_back(control(key, field, block.get(key), names, set)
                            .with({.key = key, .tip = trimmed(field.help() + usual), .enabled = can_edit}));
   }

   return nodes::column(std::move(controls));
}

} // namespace jasper::record_fields
