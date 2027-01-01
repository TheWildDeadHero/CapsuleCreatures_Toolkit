/// @file
/// See presenter_compiler.h.
#include "compilers/battles/presenter_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/assets/asset_input.h"
#include "compilers/battles/checks.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "sequences/sequence_source.h"

namespace jasper::battles
{

namespace
{

using Operation = sequence_format::Operation;

constexpr const char* kNoMotion = "none";
constexpr const char* kPragma = "#pragma once";
constexpr int kResetsVisuals = 1;
constexpr int kLeavesAfterIntro = 1;
constexpr int kStays = 2;
constexpr int kReturns = 4;

/// The sprite slots a battle leaves free for presenters.
const std::vector<int64_t> kSpriteSlots = {14, 15};

const std::vector<Operation> kSpriteOperations = {
   Operation::SprLoad, Operation::SprShow,      Operation::SprPos,    Operation::SprMove,
   Operation::SprAnim, Operation::SprObjWindow, Operation::SprAffine, Operation::SprBlend,
};

const std::vector<Operation> kOtherOperations = {
   Operation::End,  Operation::Wait,     Operation::WaitFor, Operation::Blend, Operation::BlendRamp,
   Operation::Song, Operation::SongFade, Operation::Sfx,     Operation::Jump,  Operation::Repeat,
   Operation::Next, Operation::Goto,
};

const Keys kEnterKeys = {"style", "frames", "from", PresenterCompiler::kSequence};
const Keys kExitKeys = {"style", "frames", "from", PresenterCompiler::kSequence, "when"};
const Keys kPresenterKeys = {"name", "sprite", "at", "enter", "exit", "returns", "intro", "defeat", "victory"};

bool is_one_of(const std::vector<Operation>& operations, Operation operation)
{
   return std::ranges::find(operations, operation) != operations.end();
}

std::string allowed_operations()
{
   std::vector<Operation> all = kSpriteOperations;
   append(all, kOtherOperations);
   std::vector<std::string> names = mapped(all, sequence_format::operation_name);
   std::ranges::sort(names);
   return join(names, ", ");
}

void check_sequence(const SequenceCompiler& sequence, const std::string& where)
{
   for (const SequenceCommand& command : sequence.commands())
   {
      bool is_sprite = is_one_of(kSpriteOperations, command.operation);

      if (!is_sprite && !is_one_of(kOtherOperations, command.operation))
      {
         refuse(where, ": ", sequence_format::operation_name(command.operation),
                " is not allowed in a presenter sequence (allowed: ", allowed_operations(), ")");
      }

      if (is_sprite && std::ranges::find(kSpriteSlots, command.a) == kSpriteSlots.end())
      {
         std::vector<std::string> slots = mapped(kSpriteSlots, [](int64_t slot) { return std::to_string(slot); });
         refuse(where, ": sprite slot ", command.a, ": presenter sequences use slots ", join(slots, " and "));
      }
   }

   auto resets = [](const SequenceStage& stage) { return (stage.flags & kResetsVisuals) != 0; };

   if (std::ranges::any_of(sequence.stages(), resets))
   {
      refuse(where, ": a presenter sequence may not reset the visuals");
   }
}

} // namespace

const std::vector<std::string>& PresenterCompiler::motions()
{
   static const std::vector<std::string> kMotions = {kNoMotion, "slide", "fade", kSequence, kStay};
   return kMotions;
}

const std::vector<std::string>& PresenterCompiler::edges()
{
   static const std::vector<std::string> kEdges = {"side", "left", "right", "top", "bottom"};
   return kEdges;
}

const std::vector<std::string>& PresenterCompiler::exit_when()
{
   static const std::vector<std::string> kWhen = {"send_out", "after_intro"};
   return kWhen;
}

const std::vector<std::string>& PresenterCompiler::texts()
{
   static const std::vector<std::string> kTexts = {"intro", "defeat", "victory"};
   return kTexts;
}

PresenterCompiler::PresenterCompiler(std::filesystem::path folder, const CodePage& page,
                                     std::vector<std::filesystem::path>& files, const BattleTexts& texts) :
   folder_(std::move(folder)), page_(page), files_(files), texts_(texts)
{
}

std::vector<PresenterInfo> PresenterCompiler::compile(const json::Array& entries, const std::string& where)
{
   std::vector<PresenterInfo> found;

   for (size_t i = 0; i < entries.size(); i++)
   {
      found.push_back(compile(entries[i], i, message(where, ": presenters[", i, "] (",
                                                     shown(object_in(entries[i]).get("name")), ")")));
   }

   return found;
}

PresenterInfo PresenterCompiler::compile(const json::Value& value, size_t index, const std::string& place)
{
   const json::Object& given = check_keys(value, kPresenterKeys, place);
   const json::Value& sprite = given.get("sprite");

   if (!sprite.is_null() && (sprite.text() == nullptr || !sprite.text()->starts_with("sprite:")))
   {
      refuse(place, ".sprite: a sprite asset key (\"sprite:NAME\")");
   }

   json::Value at_value = given.get("at", json::Array{0, 0});
   std::string at_place = place + ".at";

   if (at_value.array() == nullptr || at_value.array()->size() != kPair)
   {
      refuse(at_place, ": [dx, dy]");
   }

   std::vector<int> spot = mapped(*at_value.array(), [&](const json::Value& one)
   {
      return integer(one, INT8_MIN, INT8_MAX, at_place);
   });
   std::string symbol = message("kBattlePresenter", index);
   PresenterInfo made = {};
   made.name = text_in(given, "name");
   made.sprite = sprite.is_null() ? 0 : asset_key(sprite, place + ".sprite");
   made.x = spot.front();
   made.y = spot.back();
   made.enter = motion(given.get("enter"), true, place + ".enter", symbol + "Enter");
   made.exit = motion(given.get("exit"), false, place + ".exit", symbol + "Exit");
   made.flags = (made.exit.after_intro ? kLeavesAfterIntro : 0) |
                (at(motions(), made.exit.style) == kStay ? kStays : 0) |
                (flag(given, "returns", false, place) ? kReturns : 0);

   for (const std::string& text : texts())
   {
      made.texts.push_back(given.contains(text)
         ? std::optional(texts_.term_text(given.get(text), message(place, ".", text), {"party"}))
         : std::nullopt);
   }

   return made;
}

PresenterMotion PresenterCompiler::motion(const json::Value& value, bool is_enter, const std::string& place,
                                          const std::string& symbol)
{
   json::Value whole_value = value.is_null() ? json::Value(json::Object()) : value;
   const json::Object& given = check_keys(whole_value, is_enter ? kEnterKeys : kExitKeys, place);
   std::vector<std::string> styles = is_enter ? without(motions(), {kStay}) : motions();
   std::string style = one_of(given.get("style", kNoMotion), styles, place + ".style");
   bool still = style == kNoMotion || style == kStay;
   PresenterMotion made = {};
   made.style = index_of(motions(), style);
   made.frames = integer(given.get("frames", still ? 0 : kDefaultFrames), still ? 0 : 1, still ? 0 : kU8Max,
                         place + ".frames");
   made.edge = index_of(edges(), one_of(given.get("from", edges()[0]), edges(), place + ".from"));
   made.after_intro = one_of(given.get("when", exit_when()[0]), exit_when(), place + ".when") == exit_when()[1];
   made.symbol = symbol;

   if ((style == kSequence) != given.contains(kSequence))
   {
      refuse(place, ": the sequence style needs a sequence (and only it takes one)");
   }

   if (style == kSequence)
   {
      made.sequence = sequence(given.get(kSequence), symbol, place);
   }

   return made;
}

Lines PresenterCompiler::sequence(const json::Value& value, const std::string& symbol, const std::string& place)
{
   if (value.text() == nullptr || value.text()->empty())
   {
      refuse(place, ".sequence: a path");
   }

   std::filesystem::path path = full_path(folder_ / *value.text());
   std::string where = message(place, ": ", path.filename().string());
   files_.push_back(path);
   std::string text;

   try
   {
      text = read_text_file(path);
   }
   catch (const FileError& error)
   {
      refuse(place, ": cannot read ", path.string(), ": ", asset_input::reason_of(path, error));
   }

   json::Value manifest;

   try
   {
      manifest = json::parse(text);
   }
   catch (const StudioError& error)
   {
      refuse(where, ": invalid JSON (", asset_input::reason_of(path, error), ")");
   }

   std::optional<SequenceCompiler> made;

   try
   {
      if (manifest.object() == nullptr)
      {
         refuse("a sequence is an object");
      }

      made.emplace(manifest, &page_);
   }
   catch (const ManifestError& error)
   {
      refuse(where, " does not compile: ", error.what());
   }

   check_sequence(*made, where);

   // It is put into the battle's own source: the guard of a file does not belong there.
   Lines lines = kept(sequence_source::write(*made, symbol), [](const std::string& line) { return line != kPragma; });
   lines.pop_back();
   return lines;
}

} // namespace jasper::battles
