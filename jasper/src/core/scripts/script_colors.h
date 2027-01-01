/// @file
/// Finds what to color in a script source.
#pragma once

#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "panels/node.h"
#include "scripts/script_language.h"
#include "scripts/script_words.h"

namespace jasper
{

class ScriptColors
{
public:
   ScriptColors(const ScriptWords& words, const ScriptLanguage& language);

   /// The parts to color, in order.
   std::vector<CodeNode::Span> spans(const std::string& source) const;

private:
   using SpanKind = CodeNode::SpanKind;

   /// A part of the source; one without a color has no kind.
   struct Part
   {
      size_t length;
      std::optional<SpanKind> kind;
   };

   /// The part that starts at a place, or nothing.
   std::optional<Part> part_at(std::string_view source, size_t start) const;

   /// A word, or a reference to an asset such as text:GREETING.
   Part word_at(std::string_view source, size_t start) const;
   std::optional<SpanKind> kind_of(const std::string& word) const;

   std::set<std::string> keywords_;

   /// The words that begin no reference.
   std::set<std::string> reserved_;
};

} // namespace jasper
