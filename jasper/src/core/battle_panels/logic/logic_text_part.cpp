/// @file
/// See logic_text_part.h.
#include "battle_panels/logic/logic_text_part.h"

#include <set>
#include <utility>

#include "battle_panels/fields.h"
#include "battle_panels/logic/effects_panel.h"
#include "battles/logic/logic_catalog.h"
#include "battles/logic/logic_owners.h"
#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_hooks.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using SpanKind = CodeNode::SpanKind;

constexpr const char* kTextKey = "text";

/// How long the typing has to stop before the logic is checked, in seconds.
constexpr double kPause = 0.6;

/// A backslash and the character after it.
constexpr size_t kPairLength = 2;

const std::set<std::string, std::less<>>& keywords()
{
   static const std::set<std::string, std::less<>> kWords = []
   {
      std::set<std::string, std::less<>> made(effects::statement_words().begin(), effects::statement_words().end());
      made.insert(logic_catalog::mode_words().begin(), logic_catalog::mode_words().end());

      for (const auto& [kind, list] : effects::hooks::owner_kinds())
      {
         made.insert(kind);
      }

      return made;
   }();
   return kWords;
}

const std::set<std::string, std::less<>>& commands()
{
   static const std::set<std::string, std::less<>> kWords = []
   {
      std::set<std::string, std::less<>> made;

      for (const auto& [name, action] : effects::actions())
      {
         made.insert(name);
      }

      for (const auto& [name, arity] : effects::functions())
      {
         made.insert(name);
      }

      return made;
   }();
   return kWords;
}

const std::set<std::string, std::less<>>& known_names()
{
   static const std::set<std::string, std::less<>> kWords = []
   {
      std::set<std::string, std::less<>> made(logic_catalog::context_words().begin(),
                                              logic_catalog::context_words().end());

      for (const effects::HookSpec& hook : effects::hooks::all())
      {
         made.insert(hook.name);
      }

      return made;
   }();
   return kWords;
}

bool is_digit(char c)
{
   return c >= '0' && c <= '9';
}

bool is_word(char c)
{
   return is_digit(c) || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
}

size_t end_of_word(const std::string& text, size_t at)
{
   while (at < text.size() && is_word(text[at]))
   {
      at++;
   }

   return at;
}

/// The place behind a text in quotes, or the line's end when it isn't closed.
size_t end_of_text(const std::string& text, size_t start)
{
   size_t at = start + 1;

   while (at < text.size() && text[at] != '\n' && text[at] != '"')
   {
      // A backslash takes the character after it along.
      bool is_pair = text[at] == '\\' && at + 1 < text.size() && text[at + 1] != '\n';
      at += is_pair ? kPairLength : 1;
   }

   return at < text.size() && text[at] == '"' ? at + 1 : at;
}

/// The words the editor offers, sorted.
std::vector<std::string> offered_words(const BattleProject& battle)
{
   std::vector<std::string> known = logic_catalog::words(battle);
   std::set<std::string> words(known.begin(), known.end());
   words.insert(effects::statement_words().begin(), effects::statement_words().end());

   for (const auto& [name, action] : effects::actions())
   {
      words.insert(name);
   }

   return {words.begin(), words.end()};
}

} // namespace

std::vector<CodeNode::Span> logic_colors(const std::string& text)
{
   std::vector<CodeNode::Span> spans;
   size_t at = 0;

   while (at < text.size())
   {
      size_t start = at;
      std::optional<SpanKind> kind;

      if (text[at] == '#')
      {
         at = std::min(text.find('\n', at), text.size());
         kind = SpanKind::Comment;
      }
      else if (text[at] == '"')
      {
         at = end_of_text(text, at);
         kind = SpanKind::Text;
      }
      else if (is_digit(text[at]))
      {
         at = end_of_word(text, at);
         kind = SpanKind::Number;
      }
      else if (is_word(text[at]))
      {
         at = end_of_word(text, at);
         std::string_view word = std::string_view(text).substr(start, at - start);
         kind = keywords().contains(word) ? std::optional(SpanKind::Keyword)
            : commands().contains(word) ? std::optional(SpanKind::Type)
            : known_names().contains(word) ? std::optional(SpanKind::Reference) : std::nullopt;
      }
      else
      {
         at++;
      }

      if (kind)
      {
         spans.push_back({start, at - start, *kind});
      }
   }

   return spans;
}

std::vector<std::string> logic_completions(const std::string& before, const std::vector<std::string>& words)
{
   size_t start = before.size();

   while (start > 0 && (is_word(before[start - 1]) || before[start - 1] == '.'))
   {
      start--;
   }

   std::string typed = lowered(std::string_view(before).substr(start));
   std::vector<std::string> found;

   if (typed.empty())
   {
      return found;
   }

   // The editor replaces the last word alone, so what stands before its last point is left out.
   size_t point = typed.rfind('.');
   size_t shown_from = point == std::string::npos ? 0 : point + 1;

   for (const std::string& word : words)
   {
      if (lowered(word).starts_with(typed))
      {
         found.push_back(word.substr(shown_from));
      }
   }

   return found;
}

LogicTextPart::LogicTextPart(EffectsPanel& panel) : panel_(panel)
{
}

void LogicTextPart::go_to(int line)
{
   if (line > 0)
   {
      target_ = {.number = ++jumps_, .line = line, .column = 1};
   }
}

bool LogicTextPart::has_typed() const
{
   return typed_.has_value();
}

void LogicTextPart::forget()
{
   typed_.reset();
   waiting_.clear();
   target_.reset();
}

void LogicTextPart::take_typed()
{
   waiting_.clear();

   if (std::optional<Typed> typed = std::exchange(typed_, std::nullopt))
   {
      constexpr const char* kLabel = "Edit logic text";
      panel_.edit(kLabel, [&]
      {
         logic_owners::write(panel_.project().effect_source(typed->file), typed->text, kLabel);
      });
   }
}

void LogicTextPart::type(const std::string& file, const std::string& text)
{
   typed_ = {file, text};
   waiting_.set(panel_.wait(kPause, [this] { take_typed(); }));
}

Node LogicTextPart::node(const BattleProject& battle, const std::vector<LogicProblem>& problems)
{
   std::optional<std::string> file = panel_.file();

   if (!file)
   {
      return nodes::label("The battle has no effect source yet (Add logic starts one).");
   }

   std::string text = typed_ && typed_->file == *file ? typed_->text
                                                      : battle.effect_source(*file).data().text_or(kTextKey, "");
   CodeNode code = {.text = std::move(text), .commit = [this, name = *file](const std::string& typed)
   {
      type(name, typed);
   }, .color = logic_colors, .complete = [words = offered_words(battle)](const std::string& before)
   {
      return logic_completions(before, words);
   }, .help = {}};
   code.target = target_;
   std::vector<ListEntry> entries;

   for (size_t i = 0; i < problems.size(); i++)
   {
      const LogicProblem& one = problems[i];
      entries.push_back({.id = std::to_string(i), .text = one.text(),
                         .style = one.is_error ? TextStyle::Error : TextStyle::Warning});

      if (one.file == *file && one.line > 0)
      {
         code.marks.push_back({.line = one.line, .column = std::max(one.column, 1), .is_error = one.is_error,
                               .message = one.message});
      }
   }

   return nodes::split(false, {
      nodes::column({
         nodes::label(*file, TextStyle::Muted),
         Node{.kind = std::move(code), .key = "source " + *file, .fills = true},
      }).with({.fills = true}),
      nodes::list(std::move(entries), "", [this, problems](const std::string& id)
      {
         const LogicProblem& one = problems.at(static_cast<size_t>(written_number(id).value_or(0)));
         panel_.open_text(one.file, one.line);
      }).with({.key = "logic messages"}),
   });
}

} // namespace jasper::battle_edits::views
