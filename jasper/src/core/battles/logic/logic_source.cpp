/// @file
/// See logic_source.h.
#include "battles/logic/logic_source.h"

#include <algorithm>

#include "battles/battle_project.h"
#include "battles/entry_tools.h"
#include "battles/logic/logic_cache.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_lexer.h"
#include "compilers/effects/effect_parser.h"

namespace jasper::battle_edits
{

namespace
{

constexpr const char* kOwner = "owner";
constexpr const char* kOwners = "owners";
constexpr const char* kText = "text";
constexpr const char* kBlanks = " \t";

// The words an owner's block starts with: KIND "NAME" {
constexpr size_t kNameWord = 1;
constexpr size_t kBraceWord = 2;

std::string without_line_ends(const std::string& text)
{
   return text.substr(0, text.find_last_not_of('\n') + 1);
}

/// The text without an owner's block; the blocks around it keep one empty line between them.
std::string without(const std::string& text, const OwnerSpan& span)
{
   size_t before = span.start == 0 ? std::string::npos : text.rfind('\n', span.start - 1);
   size_t line = before == std::string::npos ? 0 : before + 1;
   bool is_alone = !is_filled(std::string_view(text).substr(line, span.start - line));
   std::string head = text.substr(0, is_alone ? line : span.start);
   std::string tail = text.substr(std::min(text.find_first_not_of(kBlanks, span.end), text.size()));
   tail.erase(0, std::min(tail.find_first_not_of('\n'), tail.size()));
   bool is_first = !is_filled(head);

   if (tail.empty())
   {
      return is_first ? std::string() : without_line_ends(head) + "\n";
   }

   return (is_first ? head : without_line_ends(head) + "\n\n") + tail;
}

/// How much deeper in brackets a word leads.
int change_of(const effects::Token& token)
{
   return token.is_symbol("{") ? 1 : token.is_symbol("}") ? -1 : 0;
}

/// Turns lines and columns into places in a text.
class Places
{
public:
   explicit Places(const std::string& text) :
      text_(text)
   {
      for (size_t i = 0; i < text.size(); i++)
      {
         if (text[i] == '\n')
         {
            lines_.push_back(i + 1);
         }
      }
   }

   size_t of(effects::Position position) const
   {
      size_t at = lines_[static_cast<size_t>(position.line - 1)];

      for (int column = 1; column < position.column; column++)
      {
         at++;

         while (at < text_.size() && is_continuation(text_[at]))
         {
            at++;
         }
      }

      return at;
   }

private:
   /// Whether a byte is inside a character of several bytes.
   static bool is_continuation(char byte)
   {
      constexpr unsigned kMask = 0xC0;
      constexpr unsigned kInside = 0x80;
      return (static_cast<unsigned char>(byte) & kMask) == kInside;
   }

   const std::string& text_;
   std::vector<size_t> lines_ = {0};
};

std::vector<OwnerSpan> spans_of(const std::string& text, const std::string& file)
{
   std::vector<effects::Token> tokens = effects::tokens_of(text, file);
   Places places(text);
   std::vector<OwnerSpan> found;
   int depth = 0;

   for (size_t i = 0; i + kBraceWord < tokens.size(); i++)
   {
      const effects::Token& token = tokens[i];
      bool starts = depth == 0 && token.kind == effects::Token::Kind::Name &&
                    effects::hooks::owner_kinds().contains(token.text) &&
                    tokens[i + kNameWord].kind == effects::Token::Kind::Text &&
                    change_of(tokens[i + kBraceWord]) > 0;

      if (!starts)
      {
         depth += change_of(token);
         continue;
      }

      const std::string& name = tokens[i + kNameWord].text;
      i += kBraceWord;

      for (depth = 1; depth > 0 && i + 1 < tokens.size();)
      {
         depth += change_of(tokens[++i]);
      }

      found.push_back({.kind = token.text, .name = name, .start = places.of(token.position),
                       .end = places.of(tokens[i].position) + 1, .line = token.position.line});
   }

   return found;
}

LogicCache::Read read(const std::string& file, Document& document, const std::string& text)
{
   LogicCache::Read made = {.file = file, .text = text};

   try
   {
      effects::ParsedLogic parsed = effects::parse_logic(text, file);
      auto source = std::make_shared<LogicSource>();
      source->file = file;
      source->document = &document;
      source->text = text;
      source->tree = *parsed.tree.object();
      source->positions = std::move(parsed.positions);
      std::vector<OwnerSpan> spans = spans_of(text, file);

      for (const json::Object* node : source->tree.objects(kOwners))
      {
         if (node->contains(kOwner) && source->owners.size() < spans.size())
         {
            source->owners.push_back({.node = node, .span = spans[source->owners.size()]});
         }
      }

      made.source = std::move(source);
   }
   catch (const effects::EffectError& error)
   {
      made.error = error;
   }

   return made;
}

const LogicCache::Read& read(const BattleProject& project, const std::string& file)
{
   Document& document = project.effect_source(file);
   std::string text = document.data().text_or(kText, "");
   LogicCache::Read& kept = project.logic_cache().sources[&document];

   if (kept.file != file || kept.text != text || (kept.source == nullptr && !kept.error))
   {
      kept = read(file, document, text);
   }

   return kept;
}

} // namespace

std::string LogicProblem::text() const
{
   std::string where = file.empty() ? "logic" : file;
   std::string place = line > 0 ? ::jasper::message(where, ":", line, ":", column) : where;
   return place + (is_error ? ": error: " : ": warning: ") + message;
}

std::string LogicSource::splice(const std::map<size_t, std::optional<std::string>>& changes) const
{
   std::string result = text;

   // From the end, so the places of the others stay right.
   for (auto change = changes.rbegin(); change != changes.rend(); ++change)
   {
      const OwnerSpan& span = owners[change->first].span;
      result = change->second ? result.substr(0, span.start) + *change->second + result.substr(span.end)
                              : without(result, span);
   }

   return result;
}

std::string LogicSource::splice(size_t owner, const std::optional<std::string>& block) const
{
   return splice({{owner, block}});
}

namespace logic_sources
{

SharedSource of(const BattleProject& project, const std::string& file)
{
   const LogicCache::Read& found = read(project, file);

   if (found.source == nullptr)
   {
      throw DocumentError(found.error->what());
   }

   return found.source;
}

std::optional<LogicProblem> problem_of(const BattleProject& project, const std::string& file)
{
   const LogicCache::Read& found = read(project, file);

   if (!found.error)
   {
      return std::nullopt;
   }

   effects::Position place = found.error->position();
   return LogicProblem{.file = file, .line = place.line, .column = place.column, .is_error = true,
                       .message = found.error->text()};
}

std::vector<SharedSource> all(const BattleProject& project)
{
   std::vector<SharedSource> sources;

   for (const auto& [file, document] : project.effects())
   {
      sources.push_back(of(project, file));
   }

   return sources;
}

} // namespace logic_sources

} // namespace jasper::battle_edits
