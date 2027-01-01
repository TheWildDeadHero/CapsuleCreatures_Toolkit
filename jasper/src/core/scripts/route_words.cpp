/// @file
/// See route_words.h.
#include "scripts/route_words.h"

#include <algorithm>

#include "text.h"
#include "unicode.h"

namespace jasper::route_words
{

namespace
{

constexpr const char* kBlanks = " \t\r";

/// A step that switches an option.
Step option(const std::string& word, const std::string& effect)
{
   return {word, {"on", "off"}, message(word, " on | off: ", effect)};
}

std::vector<Step> make_steps()
{
   const std::vector<std::string> directions = {"up", "down", "left", "right"};
   std::vector<std::string> facings = directions;
   facings.insert(facings.end(), {"toward", "away", "original"});
   std::vector<Step> steps;

   for (const std::string& name : directions)
   {
      steps.push_back({name, {}, name + " [n]: walks n cells (1-255, 1 when left out)"});
   }

   std::vector<Step> others = {
      {"random", {}, "one step in a random direction"},
      {"toward", {}, "one step towards the player"},
      {"away", {}, "one step away from the player"},
      {"forward", {}, "one step the way it faces"},
      {"backward", {}, "one step backwards; it keeps facing the same way"},
      {"jump", {}, "jump dx dy: jumps to a cell up to 8 away (jump 0 0: in place)"},
      {"wait", {}, "wait n: waits n frames (1-65535)"},
      {"face", facings, "face DIRECTION: turns; towards or away from the player, or back to the facing of its page"},
      {"turn", {"right", "left", "around", "random"}, "turns 90 degrees right or left, 180 degrees, or at random"},
      {"set", {}, "set FLAG: sets a flag of the scripts"},
      {"clear", {}, "clear FLAG: clears a flag of the scripts"},
      {"speed", {}, "speed n: 1-4, 2 is walking; the player's too for the rest of the route"},
      {"frequency", {}, "frequency n: 1-5, how often it moves by itself; 5 is at once"},
      option("walk_anim", "its legs move while it walks"),
      option("step_anim", "its legs move while it stands"),
      option("direction_fix", "it keeps facing the same way"),
      option("through", "it walks through everything"),
      option("on_top", "it is drawn over everything"),
      {"sprite", {}, "sprite sprite:NAME: changes the sprite"},
      {"show", {}, "shows the sprite"},
      {"hide", {}, "hides the sprite; it still blocks"},
      {"in_place", directions, "in_place DIRECTION [speed]: walks in place for the time of one step, facing there"},
      {"step", {}, "step NAME [n]: a step of the game's own; waits until it is done"},
   };
   steps.insert(steps.end(), others.begin(), others.end());
   return steps;
}

} // namespace

const std::vector<Step>& steps()
{
   static const std::vector<Step> kSteps = make_steps();
   return kSteps;
}

std::vector<std::string> words()
{
   std::vector<std::string> words;
   std::ranges::transform(steps(), std::back_inserter(words), &Step::word);
   return words;
}

const Step* find(const std::string& word)
{
   auto found = std::ranges::find(steps(), word, &Step::word);
   return found != steps().end() ? &*found : nullptr;
}

std::vector<std::string> next_words(const std::string& line_start, const std::vector<std::string>& flags)
{
   std::string line = single_spaced(line_start);
   bool has_ended = !line_start.empty() && std::string_view(kBlanks).find(line_start.back()) != std::string_view::npos;

   if (line.empty() || (line.find(' ') == std::string::npos && !has_ended))
   {
      return words();
   }

   std::string word = split_once(line, ' ').first;

   if (word == "set" || word == "clear")
   {
      return flags;
   }

   const Step* step = find(word);
   return step != nullptr ? step->arguments : std::vector<std::string>();
}

std::vector<CodeNode::Span> colors(const std::string& text)
{
   std::vector<CodeNode::Span> spans;
   size_t start = 0;

   for (const std::string& line : split(text, '\n'))
   {
      size_t first = line.find_first_not_of(kBlanks);

      if (first != std::string::npos)
      {
         size_t end = std::min(line.find_first_of(kBlanks, first), line.size());

         if (line[first] == '#')
         {
            spans.push_back({start + first, line.size() - first, CodeNode::SpanKind::Comment});
         }
         else if (find(line.substr(first, end - first)) != nullptr)
         {
            spans.push_back({start + first, end - first, CodeNode::SpanKind::Keyword});
         }
      }

      start += line.size() + 1;
   }

   return spans;
}

} // namespace jasper::route_words
