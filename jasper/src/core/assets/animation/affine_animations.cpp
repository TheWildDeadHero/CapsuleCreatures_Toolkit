/// @file
/// See affine_animations.h.
#include "assets/animation/affine_animations.h"

#include <algorithm>
#include <cmath>
#include <limits>
#include <map>
#include <set>

#include "assets/animation/affine_math.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::affine_animations
{

namespace
{

constexpr const char* kSpace = "af";
constexpr size_t kLineLength = 120;
constexpr const char* kIndent = "   ";

constexpr const char* kXScale = "x_scale";
constexpr const char* kYScale = "y_scale";
constexpr const char* kRotation = "rotation";
constexpr const char* kDuration = "duration";
constexpr const char* kCount = "count";
constexpr const char* kTarget = "target";

/// A value without its fraction; the error's words are the Python editor's.
int64_t whole_of(const json::Value& value, const std::string& kind)
{
   constexpr double kTooLarge = 9.2e18;

   if (value.integer() != nullptr)
   {
      return *value.integer();
   }

   if (value.flag() != nullptr)
   {
      return *value.flag() ? 1 : 0;
   }

   if (value.decimal() != nullptr && std::abs(*value.decimal()) < kTooLarge)
   {
      return static_cast<int64_t>(*value.decimal());
   }

   constexpr int kDecimal = 10;
   std::optional<int64_t> written = value.text() != nullptr ? whole_number(*value.text(), kDecimal) : std::nullopt;

   if (!written)
   {
      throw DocumentError(message(kind, ": ", json::repr(value), " is no whole number"));
   }

   return *written;
}

int field(const json::Object& entry, const char* name, int lowest, int highest)
{
   std::string kind = *entry.text("op");
   int64_t value = whole_of(entry.get(name, 0), kind);

   if (value < lowest || value > highest)
   {
      throw DocumentError(message(kind, " ", name, " ", value, " is outside ", lowest, " to ", highest));
   }

   return static_cast<int>(value);
}

std::vector<std::string> check_commands(const std::string& name, const json::Array* commands)
{
   if (commands == nullptr || commands->empty())
   {
      return {message(name, ": no commands")};
   }

   std::vector<std::string> found;

   for (size_t i = 0; i < commands->size(); i++)
   {
      try
      {
         AffineCommand command = compile((*commands)[i]);

         if (command.a == AffineCommand::kJump && static_cast<size_t>(command.b) >= commands->size())
         {
            found.push_back(message(name, " command ", i, ": jump to ",
                                    json::words((*commands)[i].object()->get(kTarget)), ", past the last command"));
         }
      }
      catch (const DocumentError& e)
      {
         found.push_back(message(name, " command ", i, ": ", e.what()));
      }
   }

   const json::Object* last = (*commands)[commands->size() - 1].object();
   json::Value kind = last != nullptr ? last->get("op") : json::Value();

   if (!kind.is(kEnd) && !kind.is(kJump))
   {
      found.push_back(message(name, ": the last command is ", json::repr(kind),
                              ": an animation ends with end or jump"));
   }

   return found;
}

/// A command as the engine's C++ writes it.
std::string source_of(const json::Object& command)
{
   std::string kind = *command.text("op");
   std::vector<std::string> values;

   for (const std::string& name : fields_of(kind))
   {
      values.push_back(to_text(whole_of(command.get(name, 0), kind)));
   }

   return message(kSpace, "::", kind, "(", join(values, ", "), ")");
}

/// The constant of an animation: kSpinFastAffine for spin_fast.
std::string symbol_of(const std::string& name)
{
   std::string symbol = "k";

   for (const std::string& part : split(name, '_'))
   {
      symbol += part.empty() ? "" : capitals(part.substr(0, 1)) + part.substr(1);
   }

   return symbol + "Affine";
}

} // namespace

const std::vector<std::string>& kinds()
{
   static const std::vector<std::string> kKinds = {kFrame, kLoop, kJump, kEnd};
   return kKinds;
}

const std::vector<std::string>& fields_of(const std::string& kind)
{
   static const std::map<std::string, std::vector<std::string>> kFields = {
      {kFrame, {kXScale, kYScale, kRotation, kDuration}}, {kLoop, {kCount}}, {kJump, {kTarget}}};
   static const std::vector<std::string> kNone;
   auto found = kFields.find(kind);
   return found != kFields.end() ? found->second : kNone;
}

json::Object new_command(const std::string& kind)
{
   json::Object made = {{"op", kind}};

   for (const std::string& field : fields_of(kind))
   {
      made.set(field, 0);
   }

   return made;
}

json::Object sample()
{
   constexpr int kOne = affine_math::kScaleOne;
   constexpr int kSpinTurn = 4;
   constexpr int kPulse = 16;
   constexpr int kPulseFrames = 8;
   constexpr int kPulses = 3;
   constexpr int kSquash = 8;
   constexpr int kSquashFrames = 12;
   auto frame = [](int x, int y, int turn = 0, int frames = 0)
   {
      return json::Object{{"op", kFrame}, {kXScale, x}, {kYScale, y}, {kRotation, turn}, {kDuration, frames}};
   };
   auto with = [](const char* kind, int value)
   {
      json::Object made = new_command(kind);
      made.set(fields_of(kind).front(), value);
      return made;
   };
   auto animation = [](const char* name, json::Array commands)
   {
      return json::Object{{"name", name}, {"cmds", std::move(commands)}};
   };
   return {{"schema", kSchema},
           {"anims",
            json::Array
            {
               animation("spin", {frame(0, 0, kSpinTurn, 1), with(kJump, 0)}),
               animation("pulse", {frame(kOne, kOne), with(kLoop, 0), frame(kPulse, kPulse, 0, kPulseFrames),
                                   frame(-kPulse, -kPulse, 0, kPulseFrames), with(kLoop, kPulses), new_command(kEnd)}),
               animation("squash", {frame(kOne, kOne), frame(-kSquash, kSquash, 0, kSquashFrames),
                                    frame(kSquash, -kSquash, 0, kSquashFrames), with(kJump, 1)}),
            }}};
}

AffineCommand compile(const json::Value& value)
{
   constexpr int kMostByte = std::numeric_limits<uint8_t>::max();

   if (value.object() == nullptr)
   {
      throw DocumentError("a command is an object");
   }

   const json::Object& entry = *value.object();
   std::string kind = entry.text_or("op", "");

   if (kind == kFrame)
   {
      int x = field(entry, kXScale, std::numeric_limits<int16_t>::min(), std::numeric_limits<int16_t>::max());
      int y = field(entry, kYScale, std::numeric_limits<int16_t>::min(), std::numeric_limits<int16_t>::max());
      int turn = field(entry, kRotation, std::numeric_limits<int8_t>::min(), std::numeric_limits<int8_t>::max());
      int frames = field(entry, kDuration, 0, kMostByte);

      if (x >= AffineCommand::kLoop)
      {
         constexpr int kDigits = 4;
         throw DocumentError(message("frame x_scale 0x",
                                     lowered(hex_text(static_cast<uint32_t>(x), kDigits)).substr(std::size("0x") - 1),
                                     " is a command type value"));
      }

      return {x, y, static_cast<uint8_t>(turn), frames};
   }

   if (kind == kLoop)
   {
      return {AffineCommand::kLoop, field(entry, kCount, 0, kMostByte)};
   }

   if (kind == kJump)
   {
      return {AffineCommand::kJump, field(entry, kTarget, 0, kMostByte)};
   }

   if (kind == kEnd)
   {
      return {AffineCommand::kEnd};
   }

   throw DocumentError(message("unknown command ", json::repr(entry.get("op")), " (one of ", join(kinds(), ", "),
                               ")"));
}

std::vector<AffineCommand> compile_all(const json::Object& animation)
{
   std::vector<AffineCommand> commands;
   const json::Array* given = animation.array("cmds");

   for (const json::Value& command : given != nullptr ? *given : json::Array())
   {
      commands.push_back(compile(command));
   }

   return commands;
}

std::vector<std::string> check(const json::Object& data)
{
   std::vector<std::string> found;

   if (!data.get("schema").is(kSchema))
   {
      found.push_back(message("schema is ", json::repr(data.get("schema")), ", not ", json::repr(kSchema)));
   }

   const json::Array* animations = data.array("anims");

   if (animations == nullptr)
   {
      found.emplace_back("'anims' is not a list");
      return found;
   }

   std::set<std::string> names;

   for (size_t i = 0; i < animations->size(); i++)
   {
      const json::Object* animation = (*animations)[i].object();
      json::Value name = animation != nullptr ? animation->get("name") : json::Value();

      if (name.text() == nullptr || !is_plain_identifier(*name.text()))
      {
         found.push_back(message("animation ", i, ": name ", json::repr(name), " is not an identifier"));
      }
      else if (names.contains(*name.text()))
      {
         found.push_back(message("animation ", i, ": name ", json::repr(name), " is used twice"));
      }

      std::string shown = json::words(name);
      names.insert(shown);
      std::ranges::copy(check_commands(shown, animation != nullptr ? animation->array("cmds") : nullptr),
                        std::back_inserter(found));
   }

   return found;
}

std::string export_header(const json::Object& data, const std::string& source)
{
   if (std::vector<std::string> problems = check(data); !problems.empty())
   {
      throw DocumentError(join(problems, "; "));
   }

   std::vector<std::string> lines = {
      message("// Generated by the Studio's affine animation editor", source.empty() ? "" : " from ", source,
              ": do not edit."),
      message("// Include it where `namespace ", kSpace, " = capsule::screen::affine;` is in scope."),
      "#pragma once",
      "",
   };

   for (const json::Object* animation : data.objects("anims"))
   {
      std::string name = *animation->text("name");
      std::string symbol = symbol_of(name);
      std::vector<std::string> commands;

      for (const json::Object* command : animation->objects("cmds"))
      {
         commands.push_back(source_of(*command));
      }

      std::string head = message("inline constexpr ", kSpace, "::Cmd ", symbol, "[] = {");
      std::string line = message(head, join(commands, ", "), "};");
      lines.push_back(message("/// Affine animation ", name, " (", commands.size(), " commands)."));

      if (line.size() <= kLineLength)
      {
         lines.push_back(line);
      }
      else
      {
         lines.push_back(head);
         std::ranges::transform(commands, std::back_inserter(lines),
                                [](const std::string& command) { return message(kIndent, command, ","); });
         lines.emplace_back("};");
      }

      lines.emplace_back("/// Its table (a sprite template's affine animations).");
      lines.push_back(message("inline constexpr const ", kSpace, "::Cmd* ", symbol, "Table[] = {", symbol, "};"));
      lines.emplace_back("");
   }

   return join(lines, "\n");
}

bool write_if_changed(const std::filesystem::path& path, const std::string& text)
{
   if (is_there(path) && read_text_file(path) == text)
   {
      return false;
   }

   write_text_file(path, text);
   return true;
}

} // namespace jasper::affine_animations
