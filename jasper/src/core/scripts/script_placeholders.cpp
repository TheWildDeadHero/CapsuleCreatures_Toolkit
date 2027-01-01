/// @file
/// See script_placeholders.h.
#include "scripts/script_placeholders.h"

#include <algorithm>
#include <cstdint>

#include "errors.h"
#include "json/json_text.h"
#include "scripts/script_error.h"
#include "sequences/sequence_format.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kMaxVariableDigits = 10;

/// The bits of a text's character in a record.
constexpr int kTextWidth = 8;

/// Runs text code, with its errors as the scripts'.
template <typename Work>
auto rephrased(const Work& work)
{
   try
   {
      return work();
   }
   catch (const ManifestError& error)
   {
      throw ScriptError(error.what());
   }
}

} // namespace

const char* ScriptPlaceholders::extra_key(Kind kind)
{
   switch (kind)
   {
   case Kind::Term:
      return "form";

   case Kind::Record:
      return "slot";

   default:
      return nullptr;
   }
}

ScriptPlaceholders::ScriptPlaceholders(const json::Object& manifest, std::shared_ptr<const CodePage> page,
                                       const ScriptBattle& battle)
   : page_(std::move(page))
{
   json::Value given = manifest.get("placeholders", json::Object());

   if (given.object() == nullptr)
   {
      throw ScriptError("placeholders: an object of name -> binding");
   }

   terms_ = rephrased([&] { return terms_of(manifest); });
   auto codes = rephrased([&] { return text_format::field_placeholders(given.object()->keys()); });
   std::map<std::string, int> widths;

   for (const auto& [name, value] : *given.object())
   {
      std::string where = message("placeholder {", name, "}");
      std::vector<Kind> kinds;

      for (size_t i = 0; i < kKinds.size(); i++)
      {
         if (value.object() != nullptr && value.object()->contains(kKinds[i]))
         {
            kinds.push_back(static_cast<Kind>(i));
         }
      }

      if (kinds.size() != 1)
      {
         throw ScriptError(message(where, ": a binding with one of ",
                                   join({kKinds.begin(), kKinds.end()}, ", ")));
      }

      const char* key = kKinds[static_cast<size_t>(kinds[0])];
      const char* extra = extra_key(kinds[0]);
      std::vector<std::string> unknown = value.object()->keys();
      std::erase_if(unknown, [&](const std::string& k) { return k == key || (extra != nullptr && k == extra); });

      if (!unknown.empty())
      {
         throw ScriptError(message(where, ": unknown keys ", sequence_values::listed(unknown)));
      }

      Binding binding = {name, kinds[0], value.object()->get(key), *value.object()};
      widths[name] = width_of(binding, where, battle);
      bindings_.push_back(std::move(binding));
   }

   if (manifest.contains("placeholders"))
   {
      field_ = FieldText{page_, codes, widths, terms_};
   }
}

const std::vector<ScriptPlaceholders::Binding>& ScriptPlaceholders::bindings() const
{
   return bindings_;
}

const std::optional<FieldText>& ScriptPlaceholders::field() const
{
   return field_;
}

int ScriptPlaceholders::text_codes(const ScriptBattle::Role& role)
{
   return role.width == kTextWidth && role.count > 1 ? std::min(role.count, kMaxCodes) : 0;
}

int ScriptPlaceholders::width_of(const Binding& binding, const std::string& where, const ScriptBattle& battle) const
{
   switch (binding.kind)
   {
   case Kind::Name:
   {
      const int64_t* length = binding.value.integer();

      if (length == nullptr || *length < 1 || *length > kMaxCodes)
      {
         throw ScriptError(message(where, ": a name slot holds 1-", kMaxCodes, " characters"));
      }

      return static_cast<int>(*length);
   }

   case Kind::Variable:
      if (binding.value.text() == nullptr)
      {
         throw ScriptError(where + ": var names a declared variable");
      }

      return kMaxVariableDigits;

   case Kind::Term:
      return static_cast<int>(term_codes(binding).size()) - 1;

   case Kind::Record:
      break;
   }

   const std::string* name = binding.value.text();
   const ScriptBattle::Role* role = name != nullptr ? battle.role(*name) : nullptr;

   if (role == nullptr)
   {
      std::vector<std::string> names;
      std::transform(battle.roles.begin(), battle.roles.end(), std::back_inserter(names),
                     [](const ScriptBattle::Role& known) { return known.name; });
      throw ScriptError(message(where, ": record names a record role (", join(names, ", "), ")"));
   }

   json::Value slot = binding.fields.get("slot", 0);

   if (slot.integer() == nullptr || *slot.integer() < 0 || *slot.integer() >= battle.party_size)
   {
      throw ScriptError(message(where, ": slot is a party slot, 0-", battle.party_size - 1));
   }

   int codes = text_codes(*role);
   int64_t highest = std::min((int64_t{1} << role->width) - 1, int64_t{INT32_MAX});
   return codes > 0 ? codes : static_cast<int>(std::to_string(highest).size());
}

CodePage::Codes ScriptPlaceholders::term_codes(const Binding& binding) const
{
   CodePage::Codes codes = rephrased([&]
   {
      return codes_of_term(terms_, binding.value, binding.fields.get("form", kOneForm), *page_,
                           message("placeholder {", binding.name, "}"));
   });
   codes.push_back(text_format::kEnd);
   return codes;
}

} // namespace jasper
