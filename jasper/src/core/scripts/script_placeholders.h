/// @file
/// The placeholders and terms a scripts manifest gives the game's field texts.
#pragma once

#include <array>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "game_text/field_text.h"
#include "json/value.h"
#include "scripts/script_battle.h"

namespace jasper
{

class ScriptPlaceholders
{
public:
   /// Where a placeholder's text comes from, in the engine's order.
   enum class Kind
   {
      Name,
      Variable,
      Term,
      Record,
   };

   /// The keys of the kinds.
   static constexpr std::array<const char*, 4> kKinds = {"name", "var", "term", "record"};

   /// The key a kind may have besides its own, or null.
   static const char* extra_key(Kind kind);

   /// @name The keys of a term with two forms
   ///@{
   static constexpr const char* kOneForm = "one";
   static constexpr const char* kManyForm = "many";
   ///@}

   struct Binding
   {
      std::string name;
      Kind kind;
      json::Value value;
      json::Object fields;   ///< All of its keys.
   };

   /// Most characters of a name, a term or a record's text.
   static constexpr int kMaxCodes = 24;

   /// Reads a scripts manifest; throws ScriptError.
   ScriptPlaceholders(const json::Object& manifest, std::shared_ptr<const CodePage> page, const ScriptBattle& battle);

   const std::vector<Binding>& bindings() const;

   /// The markup of field texts, or nothing when the manifest declares no placeholders: braces then are characters.
   const std::optional<FieldText>& field() const;

   /// How many characters a role's text has, or 0 for a number.
   static int text_codes(const ScriptBattle::Role& role);

   /// The codes of a term binding's text; throws ScriptError.
   CodePage::Codes term_codes(const Binding& binding) const;

private:
   /// Checks a binding's values.
   /// @return the most cells it prints
   int width_of(const Binding& binding, const std::string& where, const ScriptBattle& battle) const;

   std::shared_ptr<const CodePage> page_;
   json::Object terms_;
   std::vector<Binding> bindings_;
   std::optional<FieldText> field_;
};

} // namespace jasper
