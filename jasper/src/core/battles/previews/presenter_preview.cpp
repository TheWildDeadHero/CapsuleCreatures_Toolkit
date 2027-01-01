/// @file
/// See presenter_preview.h.
#include "battles/previews/presenter_preview.h"

#include <algorithm>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/content/party_edits.h"
#include "battles/structure/formats.h"
#include "battles/structure/messages.h"
#include "battles/structure/terms.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/presenter_compiler.h"
#include "files.h"
#include "game_text/code_page.h"
#include "numbers.h"

namespace jasper::battle_edits::presenter_previews
{

namespace
{

using battles::BattleInfo;
using battles::PresenterCompiler;

constexpr const char* kSlide = "slide";
constexpr const char* kNone = "none";
constexpr const char* kStyle = "style";
constexpr const char* kFrom = "from";
constexpr const char* kFrames = "frames";
constexpr const char* kIntro = "intro";
constexpr const char* kSprite = "sprite";
constexpr const char* kSideEdge = "side";
constexpr const char* kLeft = "left";
constexpr const char* kTop = "top";
constexpr const char* kRight = "right";

/// The sizes a console's sprites can have, the first that fits is taken.
constexpr Size kSizes[] = {
   {8, 8}, {8, 16}, {16, 8}, {8, 32}, {16, 16}, {32, 8}, {16, 32}, {32, 16}, {32, 32}, {32, 64}, {64, 32}, {64, 64},
};

/// How a presenter moves, for people.
std::string motion_text(const json::Object& motion, bool enters)
{
   std::string style = motion.text_or(kStyle, PresenterCompiler::motions().front());
   std::string frames = json::words(motion.get(kFrames, PresenterCompiler::kDefaultFrames));

   if (style == kNone)
   {
      return "at once";
   }

   if (style == PresenterCompiler::kStay)
   {
      return style;
   }

   if (style == PresenterCompiler::kSequence)
   {
      return message("sequence ", motion.text_or(PresenterCompiler::kSequence, ""), ", ", frames, " frames");
   }

   if (style == kSlide)
   {
      return message("slide ", enters ? "from" : "to", " ",
                     motion.text_or(kFrom, PresenterCompiler::edges().front()), ", ", frames, " frames");
   }

   return message(style, ", ", frames, " frames");
}

json::Object child_of(const json::Object& entry, const char* key)
{
   return entry.child(key) != nullptr ? *entry.child(key) : json::Object();
}

using Point = std::pair<int, int>;

/// Where a sliding picture is outside the screen.
Point outside_of(const battles::PresenterMotion& motion, const Point& at_rest, const Size& size)
{
   std::string edge = at(PresenterCompiler::edges(), motion.edge);

   if (edge == kSideEdge)
   {
      edge = at_rest.first + size.first / kHalves < kScreenWidth / kHalves ? kLeft : kRight;
   }

   return edge == kLeft    ? Point(-size.first, at_rest.second)
          : edge == kRight ? Point(kScreenWidth, at_rest.second)
          : edge == kTop   ? Point(at_rest.first, -size.second)
                           : Point(at_rest.first, kScreenHeight);
}

} // namespace

const std::vector<std::string>& cues()
{
   static const std::vector<std::string> kCues = {kEnter, kExit, kReturn};
   return kCues;
}

std::pair<int64_t, int64_t> stand(const BattleProject& project, const std::optional<std::string>& format, int side)
{
   std::vector<const json::Object*> all = project.data_of(formats::kKey).objects(formats::kKey);

   if (all.empty())
   {
      deny("there is no format");
   }

   const json::Object& one = format ? battle_entries::entry(project, battle_kinds::kFormats, *format) : *all.front();
   const json::Array* sides = one.array("sides");
   std::string name = one.text_or(kName, "");

   if (side < 0 || sides == nullptr || side >= count_of(*sides))
   {
      deny("format ", name, " has no side ", side);
   }

   const json::Array* stands = one.array(formats::kStands);
   const json::Array* layout = one.array(formats::kLayout);
   json::Value place;

   if (stands != nullptr && side < count_of(*stands))
   {
      place = (*stands)[static_cast<size_t>(side)];
   }
   else if (layout != nullptr)
   {
      const json::Array* own = (*sides)[static_cast<size_t>(side)].array();
      const int64_t* first = own != nullptr && !own->empty() ? (*own)[0].integer() : nullptr;
      int64_t position = first != nullptr ? *first : 0;

      if (position >= 0 && position < count_of(*layout))
      {
         place = (*layout)[static_cast<size_t>(position)];
      }
   }

   std::optional<std::pair<int64_t, int64_t>> found = pair_of(place);

   if (!found)
   {
      deny("format ", name, " has no place for side ", side);
   }

   return *found;
}

std::string text_of(const BattleProject& project, const std::string& text, const std::string& party)
{
   json::Object words;

   for (const auto& [name, term] : terms::all(project))
   {
      words.set(name, json::Object{{"one", term.one}, {"many", term.many}});
   }

   try
   {
      return replaced(expanded_terms(text, "text", words), "{party}", party);
   }
   catch (const ManifestError& error)
   {
      deny(error.what());
   }
}

std::vector<std::string> intro(const BattleProject& project, const std::string& party,
                               const std::optional<std::string>& format, int side)
{
   const json::Object& one = battle_entries::entry(project, battle_kinds::kParties, party);
   auto [x, y] = stand(project, format, side);
   const json::Array* listed = one.array(party_edits::kPresenters);
   std::vector<json::Object> shown;

   for (const std::string& name : listed != nullptr ? listed->texts() : std::vector<std::string>())
   {
      shown.push_back(battle_entries::entry(project, battle_kinds::kPresenters, name));
   }

   std::vector<std::string> lines = {message(party, " (side ", side, ", presenters stand at ", x, ", ", y, ")")};
   std::vector<std::string> said;
   std::vector<std::string> later;

   for (const json::Object& presenter : shown)
   {
      auto [dx, dy] = pair_of(presenter.get("at")).value_or(std::pair<int64_t, int64_t>());
      std::string name = presenter.text_or(kName, "");
      lines.push_back(message("  ", name, " enters (", motion_text(child_of(presenter, kEnter), true), ") at ",
                              x + dx, ", ", y + dy, " [", presenter.text_or(kSprite, "no sprite: text only"), "]"));

      const std::string* text = presenter.text(kIntro);

      if (text != nullptr && is_filled(*text))
      {
         said.push_back(message("  ", name, ": ", text_of(project, *text, party)));
      }
   }

   if (said.empty())
   {
      const json::Object* given = project.data_of(messages::kKey).child(messages::kKey);
      std::string challenge = given != nullptr ? given->text_or("party_challenge", "") : std::string();

      if (!challenge.empty())
      {
         said.push_back("  " + text_of(project, challenge, party));
      }
   }

   append(lines, said);

   for (const json::Object& presenter : shown)
   {
      json::Object leaves = child_of(presenter, kExit);
      std::string name = presenter.text_or(kName, "");
      std::string how = motion_text(leaves, false);

      if (leaves.get(kStyle).is(PresenterCompiler::kStay))
      {
         later.push_back(message("  ", name, " stays"));
      }
      else if (leaves.get("when").is(PresenterCompiler::exit_when().back()))
      {
         lines.push_back(message("  ", name, " leaves after the intro (", how, ")"));
      }
      else
      {
         later.push_back(message("  ", name, " leaves before the first send-out (", how, ")"));
      }
   }

   append(lines, later);
   return lines;
}

std::vector<PresenterPlace> track(const BattleInfo& battle, const std::string& presenter, const Motion& wanted)
{
   int found = place_of_first(battle.presenters,
                              [&](const battles::PresenterInfo& one) { return one.name == presenter; });

   if (found < 0)
   {
      deny("no presenter ", json::repr(presenter));
   }

   int number = wanted.format ? index_of(battle.names[battle_kinds::kFormats], *wanted.format) : 0;

   if (number < 0)
   {
      deny("no format ", json::repr(*wanted.format));
   }

   const battles::FormatInfo& place = at(battle.formats, number);

   if (wanted.side < 0 || wanted.side >= place.sides)
   {
      deny("the format has sides 0 to ", place.sides - 1);
   }

   const battles::PresenterInfo& one = at(battle.presenters, found);
   bool has_sprite = one.sprite != 0;
   bool leaves = wanted.cue == kExit;
   Size size = has_sprite ? wanted.size : Size();
   const battles::PresenterMotion& motion = leaves ? one.exit : one.enter;
   const std::string& style = at(PresenterCompiler::motions(), motion.style);
   bool stays = style == PresenterCompiler::kStay;
   Point at_rest = {at(place.stands, wanted.side).x + one.x - size.first / kHalves,
                    at(place.stands, wanted.side).y + one.y - size.second / kHalves};

   if (!has_sprite || style == kNone || stays || motion.frames == 0)
   {
      return {{0, at_rest.first, at_rest.second, has_sprite && (!leaves || stays) ? kOpaque : 0}};
   }

   PresenterPlace end = {motion.frames, at_rest.first, at_rest.second, leaves ? 0 : kOpaque};

   if (style == PresenterCompiler::kSequence)
   {
      // What its own sequence does isn't shown here: it is there from the next frame on.
      end.frame = 1;
      return {{0, at_rest.first, at_rest.second, 0}, end};
   }

   std::vector<PresenterPlace> places;
   bool slides = style == kSlide;
   Point outside = slides ? outside_of(motion, at_rest, size) : at_rest;
   const Point& from = leaves ? at_rest : outside;
   const Point& to = leaves ? outside : at_rest;

   for (int frame = 0; frame < motion.frames; frame++)
   {
      int faded = kOpaque * frame / motion.frames;
      places.push_back({frame, from.first + (to.first - from.first) * frame / motion.frames,
                        from.second + (to.second - from.second) * frame / motion.frames,
                        slides ? kOpaque : leaves ? kOpaque - faded : faded});
   }

   places.push_back(end);
   return places;
}

std::map<std::string, Size> sprite_sizes(const BattleProject& project)
{
   json::Object assets;

   try
   {
      std::optional<std::filesystem::path> path = project.game_file("assets");

      if (path && is_there(*path))
      {
         assets = json::load(*path);
      }
   }
   catch (const StudioError&)
   {
      // The Assets page says what is wrong with them.
   }

   std::map<std::string, Size> found;

   for (const json::Object* asset : assets.objects("assets"))
   {
      const std::string* key = asset->text("key");
      const int64_t* width = asset->get("width").integer();
      const int64_t* height = asset->get("height").integer();

      if (asset->get("kind").is(kSprite) && key != nullptr && width != nullptr && height != nullptr)
      {
         const Size* fitting = std::ranges::find_if(kSizes, [&](const Size& size)
         {
            return size.first >= *width && size.second >= *height;
         });
         found[*key] = fitting != std::end(kSizes) ? *fitting : *std::prev(std::end(kSizes));
      }
   }

   return found;
}

} // namespace jasper::battle_edits::presenter_previews
