/// @file
/// See script_words.h.
#include "scripts/script_words.h"

#include <algorithm>

#include "scripts/route_words.h"
#include "text.h"

namespace jasper
{

namespace
{

using Words = ScriptWords::Words;
using Kind = ScriptOutline::Kind;

/// Words of a statement before its second operand.
constexpr size_t kSecondOperand = 2;

/// Words that follow certain statements.
const std::vector<std::pair<std::string, Words>> kModifiers = {
   {"all", {"lock", "release"}}, {"on", {"visible"}}, {"off", {"visible"}}, {"speed", {"fade"}}, {"swap", {"fade"}},
   {"repeat", {"route"}}, {"skip", {"route"}}, {"nowait", {"route"}},
};

/// Keywords that start no statement.
const std::set<std::string> kNoStatements = {
   "flag", "var", "const", "native", "script", "map_scripts", "of", "else", "case", "default", "not", "game", "cancel",
   "waits", "value", "yes", "no", "true", "false", "self", "player",
};

const Words kFieldWords = {"field_effect", "field_action", "flight", "darkness", "escape"};
const Words kDeclarations = {"flag", "var", "const", "native", "script", "map_scripts", "when", "movement", "mart",
                             "step"};
const Words kObjectWords = {"camera", "last", "selected", "encounter"};
const std::set<std::string> kObjectStatements = {
   "move", "face", "hide", "show", "route", "wait_moves", "place", "remove", "visible", "set_template",
};
const Words kTypes = {"u8", "u16", "u32"};

void append(Words& words, const Words& more)
{
   words.insert(words.end(), more.begin(), more.end());
}

Words joined(Words words, const Words& more)
{
   append(words, more);
   return words;
}

} // namespace

const std::vector<std::pair<std::string, std::string>>& ScriptWords::templates()
{
   static const std::vector<std::pair<std::string, std::string>> kTemplates = {
      {"lock", "lock all;"}, {"release", "release all;"}, {"wait_msg", "wait_msg;"}, {"wait_state", "wait_state;"},
      {"remove", "remove 1;"}, {"visible", "visible 1 off;"}, {"set_template", "set_template 1 pos 3 4;"},
      {"door", "door open 1 2;"}, {"weather", "weather set 3;"}, {"fade", "fade to_black speed 2;"},
      {"set_metatile", "set_metatile 1 2 5 1;"}, {"respawn", "respawn 1;"},
      {"set_warp", "set_warp dynamic town 1 2;"}, {"sound", "sound se 9;"}, {"wait_sound", "wait_sound se;"},
      {"mart", "mart shop_list;"}, {"msg", "msg \"Hello\" nowait;"}, {"msgbox", "msgbox npc \"Hello\";"},
      {"call", "call other loose;"}, {"warp", "warp town 1 2 nowait;"}, {"wait_moves", "wait_moves last;"},
      {"route", "route 1 walk_up nowait;"}, {"override", "override apply SET_NAME;"},
      {"face", "face selected opposite_player;"},
   };
   return kTemplates;
}

ScriptWords::ScriptWords(const ScriptLanguage& language)
   : lifetimes_(language.lifetimes),
     triggers_(language.triggers)
{
   auto words = [&](const char* kind) { return language.machine.words(kind); };
   Words sounds;

   for (const auto& [word, operands] : language.sounds)
   {
      sounds.push_back(word);
   }

   kinds_ = {
      {"door", words("DoorOp")}, {"weather", words("WeatherOp")}, {"fade", words("FadeOp")},
      {"set_warp", language.warp_slots}, {"sound", sounds}, {"wait_sound", words("SoundWait")},
      {"set_template", words("TemplateOp")}, {"msgbox", ScriptLanguage::kMessageBoxes},
      {"msg", {"nowait", "instant", "autoscroll"}}, {"warp", joined(language.transitions, {"nowait"})},
      {"override", {"apply", "clear"}}, {"face", joined(ScriptLanguage::kDirections, ScriptLanguage::kFaces)},
      {"call", {"loose"}}, {"field_effect", words("FieldEffectOp")}, {"field_action", words("FieldActionOp")},
      {"flight", words("FlightOp")},
   };

   for (const auto& [word, followed] : kModifiers)
   {
      for (const std::string& statement : followed)
      {
         kinds_[statement].push_back(word);
      }
   }

   for (const std::string& word : language.keywords)
   {
      if (!kNoStatements.contains(word) && !contains(lifetimes_, word) && !contains(kTypes, word))
      {
         statements_.push_back(word);
      }
   }

   append(statements_, ScriptLanguage::kFieldStatements);
   append(statements_, kFieldWords);

   // Every word there is, for the colors. Kinds of two words are no words.
   Words all(language.keywords.begin(), language.keywords.end());

   for (const Words& some : {statements_, kDeclarations, triggers_, kObjectWords, lifetimes_, Words{"glitch"}})
   {
      append(all, some);
   }

   for (const auto& [statement, kinds] : kinds_)
   {
      append(all, kinds);
   }

   for (const route_words::Step& step : route_words::steps())
   {
      all.push_back(step.word);
      append(all, step.arguments);
   }

   std::ranges::copy_if(all, std::inserter(keywords_, keywords_.end()),
                        [](const std::string& word) { return word.find(' ') == std::string::npos; });
}

const std::set<std::string>& ScriptWords::keywords() const
{
   return keywords_;
}

ScriptWords::Words ScriptWords::kinds_of(const std::string& statement) const
{
   auto found = kinds_.find(statement);
   return found != kinds_.end() ? found->second : Words();
}

// -- completion -------------------------------------------------------------------------------------------------------

ScriptWords::Words ScriptWords::completions(const std::string& text, const ScriptCheck& check) const
{
   ScriptCursor cursor(text);

   if (cursor.is_in_comment)
   {
      return {};
   }

   Words found = distinct(candidates(cursor, check));
   std::erase_if(found, [&](const std::string& word)
   {
      return !word.starts_with(cursor.partial) || word == cursor.partial;
   });
   return found;
}

std::optional<std::string> ScriptWords::help(const std::string& text, const std::string& word)
{
   const route_words::Step* step = ScriptCursor(text).block == ScriptCursor::Block::Route ? route_words::find(word)
                                                                                          : nullptr;
   return step != nullptr ? std::optional(step->help) : std::nullopt;
}

ScriptWords::Words ScriptWords::candidates(const ScriptCursor& cursor, const ScriptCheck& check) const
{
   const Words& words = cursor.words;

   switch (cursor.block)
   {
   case ScriptCursor::Block::Top:
      return words.empty()             ? kDeclarations
             : words.front() == "when" ? Words{"not", "game", "glitch"}
                                       : declaration(words);

   case ScriptCursor::Block::Mart:
      return check.outline.names(Kind::Constant);

   case ScriptCursor::Block::MapScripts:
      return map_scripts(words, check);

   case ScriptCursor::Block::Route:
      return route(words, check);

   case ScriptCursor::Block::Script:
      break;
   }

   return statement(words, check);
}

ScriptWords::Words ScriptWords::declaration(const Words& words) const
{
   bool is_variable = words.front() == "var";

   if ((!is_variable && words.front() != "flag") || words.size() < kSecondOperand)
   {
      return {};
   }

   if (words.size() == kSecondOperand)
   {
      return {":"};
   }

   bool is_after_colon = words.back() == ":";
   bool is_after_type = is_variable && contains(kTypes, words.back());
   return is_variable && is_after_colon ? kTypes : is_after_colon || is_after_type ? lifetimes_ : Words();
}

ScriptWords::Words ScriptWords::map_scripts(const Words& words, const ScriptCheck& check) const
{
   if (words.empty())
   {
      return triggers_;
   }

   if (words.back() == "->")
   {
      return check.outline.names(Kind::Script);
   }

   return ScriptLanguage::kConditionTriggers.contains(words.front())
             ? joined({"flag", "var", "->"}, check.outline.names(Kind::Constant))
             : Words{"->"};
}

ScriptWords::Words ScriptWords::route(const Words& words, const ScriptCheck& check) const
{
   if (words.empty())
   {
      return route_words::words();
   }

   if (words.front() == "set" || words.front() == "clear")
   {
      return check.outline.names(Kind::Flag);
   }

   if (words.front() == "step")
   {
      return check.outline.names(Kind::Step);
   }

   const route_words::Step* step = words.size() == 1 ? route_words::find(words.front()) : nullptr;
   return step != nullptr ? step->arguments : Words();
}

ScriptWords::Words ScriptWords::statement(const Words& words, const ScriptCheck& check) const
{
   const ScriptOutline& outline = check.outline;
   Words constants = outline.names(Kind::Constant);

   if (words.empty())
   {
      Words all = statements_;

      for (const auto& [word, text] : templates())
      {
         all.push_back(word);
      }

      return all;
   }

   const std::string& first = words.front();
   bool is_first = words.size() == 1;
   bool is_second = words.size() == kSecondOperand;

   if (first == "call" || first == "goto")
   {
      return is_first ? outline.names(Kind::Script) : kinds_of(first);
   }

   if (words.back() == "(" && words.size() >= kSecondOperand)
   {
      const std::string& kind = words[words.size() - kSecondOperand];
      return kind == "flag"     ? outline.names(Kind::Flag)
             : kind == "var"    ? outline.names(Kind::Variable)
             : kind == "script" ? outline.names(Kind::Script)
                                : Words();
   }

   if (first == "override")
   {
      return is_first ? kinds_of(first) : is_second ? check.override_sets : Words();
   }

   if (first == "mart" && is_first)
   {
      return outline.names(Kind::Mart);
   }

   if (is_first && kObjectStatements.contains(first))
   {
      return joined(joined({"self", "player"}, kObjectWords), constants);
   }

   if (first == "route" && is_second)
   {
      return joined({"{"}, outline.names(Kind::Movement));
   }

   if ((first == "set_warp" && is_second) || (first == "warp" && is_first))
   {
      return outline.names(Kind::Map);
   }

   if (first == "if" || first == "while" || first == "set" || first == "clear")
   {
      return joined({"flag", "var"}, constants);
   }

   return joined(kinds_of(first), constants);
}

} // namespace jasper
