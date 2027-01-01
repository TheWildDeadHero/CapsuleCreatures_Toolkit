/// @file
/// See sequence_compiler.h. Here are the names of a manifest and its stages.
#include "sequences/sequence_compiler.h"

#include <algorithm>

#include "compilers/manifests.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

using manifests::refuse;

namespace
{

const manifests::Keys kTopKeys = {"schema", "id", "exits", "conditions", "lists", "macros", "stages", "start"};
const manifests::Keys kMacroKeys = {"params", "body"};
const manifests::Keys kStageKeys = {"name", "flags", "tracks", "skip", "timeout", "fast_forward", "combos", "on"};
const manifests::Keys kOnKeys = {"done", "skip", "timeout", "song_end"};
const manifests::Keys kFastForwardKeys = {"keys", "speed", "cond"};
const manifests::Keys kComboKeys = {"held", "pressed", "to", "cond"};

constexpr int kDefaultSpeed = 2;

/// The exits of a stage, in the engine's order.
constexpr std::array<const char*, 4> kExits = {"done", "skip", "timeout", "song_end"};

void check(const json::Object& fields, const manifests::Keys& keys, const std::string& problem)
{
   std::vector<std::string> unknown = fields.keys();
   std::erase_if(unknown, [&](const std::string& key) { return keys.contains(key); });

   if (!unknown.empty())
   {
      refuse(problem, " ", sequence_values::listed(unknown));
   }
}

const json::Object& object_of(const json::Value& value, const std::string& where)
{
   if (value.object() == nullptr)
   {
      refuse(where, ": expected an object");
   }

   return *value.object();
}

template <typename Things>
int count_of(const Things& things)
{
   return static_cast<int>(things.size());
}

int place_of(const std::vector<json::Value>& names, const json::Value& name)
{
   auto found = std::ranges::find(names, name);
   return found != names.end() ? static_cast<int>(found - names.begin()) : -1;
}

std::vector<std::string> shown_names(const std::vector<json::Value>& names)
{
   std::vector<std::string> shown;
   std::ranges::transform(names, std::back_inserter(shown), json::words);
   return shown;
}

} // namespace

bool SequenceCommand::waits() const
{
   return operation == Operation::WaitFor || (operation == Operation::Wait && b > 0);
}

bool SequenceCombo::shadows(const SequenceCombo& later) const
{
   bool holds_too = condition == 0 && (held & ~later.held) == 0;
   return holds_too && (pressed == 0 || (later.pressed != 0 && (later.pressed & ~pressed) == 0));
}

SequenceCompiler::SequenceCompiler(const json::Value& manifest, const CodePage* page) : page_(page)
{
   json::Value stripped = manifests::strip(manifest);

   if (stripped.object() == nullptr)
   {
      refuse("expected an object");
   }

   manifest_ = *stripped.object();
   check(manifest_, kTopKeys, "unknown top-level keys");

   if (!manifest_.get("schema").is(sequence_format::kSchema))
   {
      refuse("schema must be '", sequence_format::kSchema, "'");
   }

   id_ = json::words(manifest_.get("id", "sequence"));
   exits_ = read_names(manifest_, "exits", sequence_format::kMaxExits);
   conditions_ = read_names(manifest_, "conditions", sequence_format::kMaxConditions);
   lists_ = read_names(manifest_, "lists", sequence_format::kMaxLists);
   read_macros(manifest_);
   read_stages(manifest_);

   for (const json::Object* stage : sources_)
   {
      compile_stage(*stage);
   }

   for (int i = 0; i < count_of(sources_); i++)
   {
      if (!referenced_.contains(i))
      {
         warnings_.push_back(message("stage ", json::repr(sources_[static_cast<size_t>(i)]->get("name")),
                                     " is unreachable"));
      }
   }

   if (count_of(commands_) > sequence_format::kMaxCommands)
   {
      refuse("too many commands");
   }
}

const std::vector<SequenceCommand>& SequenceCompiler::commands() const
{
   return commands_;
}

const std::vector<int>& SequenceCompiler::tracks() const
{
   return tracks_;
}

const std::vector<SequenceStage>& SequenceCompiler::stages() const
{
   return stages_;
}

const std::vector<SequenceCombo>& SequenceCompiler::combos() const
{
   return combos_;
}

int SequenceCompiler::start() const
{
   return start_;
}

const std::string& SequenceCompiler::id() const
{
   return id_;
}

std::vector<std::string> SequenceCompiler::exits() const
{
   return shown_names(exits_);
}

std::vector<std::string> SequenceCompiler::conditions() const
{
   return shown_names(conditions_);
}

std::vector<std::string> SequenceCompiler::lists() const
{
   return shown_names(lists_);
}

const std::vector<std::string>& SequenceCompiler::warnings() const
{
   return warnings_;
}

// -- names ------------------------------------------------------------------------------------------------------------

SequenceCompiler::Names SequenceCompiler::read_names(const json::Object& fields, const std::string& key, int most)
{
   Names names;

   json::Value given = fields.get(key, json::Array());

   // The engine's tool counts a text as a list of its letters.
   if (const std::string* text = given.text())
   {
      json::Array letters;
      std::ranges::for_each(*text, [&](char letter) { letters.add(std::string(1, letter)); });
      given = std::move(letters);
   }

   if (const json::Array* listed = given.array())
   {
      for (const json::Value& name : *listed)
      {
         if (place_of(names, name) < 0)
         {
            names.push_back(name);
         }
      }

      if (names.size() != listed->size() || count_of(names) > most)
      {
         refuse(key, ": at most ", most, " unique names");
      }
   }

   return names;
}

void SequenceCompiler::read_macros(const json::Object& fields)
{
   if (const json::Object* macros = fields.child("macros"))
   {
      macros_ = *macros;
   }

   for (const auto& [name, value] : macros_)
   {
      const json::Object* macro = value.object();
      bool is_macro = macro != nullptr && macro->array("body") != nullptr;

      if (is_macro)
      {
         std::vector<std::string> keys = macro->keys();
         is_macro = std::ranges::all_of(keys, [](const std::string& key) { return kMacroKeys.contains(key); });
      }

      if (!is_macro)
      {
         refuse("macro ", json::repr(name), ": needs 'body' (list) and optional 'params'");
      }
   }
}

void SequenceCompiler::read_stages(const json::Object& fields)
{
   const json::Array* given = fields.array("stages");
   sources_ = fields.objects("stages");
   bool is_filled = given != nullptr && !given->empty() && count_of(*given) <= sequence_format::kMaxStages;

   if (!is_filled || sources_.size() != given->size())
   {
      refuse("stages: 1..", sequence_format::kMaxStages, " required");
   }

   for (int i = 0; i < count_of(sources_); i++)
   {
      const json::Value& name = sources_[static_cast<size_t>(i)]->get("name");

      if (stage_index(name) != i)
      {
         refuse("stage ", json::repr(name), " defined twice");
      }
   }

   json::Value first = fields.get("start", sources_[0]->get("name"));
   start_ = stage_index(first);

   if (start_ < 0)
   {
      refuse("start: unknown stage ", json::repr(first));
   }

   referenced_ = {start_};
}

int SequenceCompiler::stage_index(const json::Value& name) const
{
   auto found = std::ranges::find_if(sources_, [&](const json::Object* stage) { return stage->get("name") == name; });
   return found != sources_.end() ? static_cast<int>(found - sources_.begin()) : -1;
}

int SequenceCompiler::target(const json::Value& value, const std::string& where)
{
   if (value.is_null())
   {
      return sequence_format::kNoTarget;
   }

   if (value.text() == nullptr || value.text()->find(':') == std::string::npos)
   {
      refuse(where, ": target must be 'stage:<name>' or 'exit:<name>'");
   }

   auto [kind, name] = split_once(*value.text(), ':');

   if (kind == "stage")
   {
      int index = stage_index(name);

      if (index < 0)
      {
         refuse(where, ": unknown stage ", json::repr(name));
      }

      referenced_.insert(index);
      return index;
   }

   if (kind != "exit")
   {
      refuse(where, ": bad target kind ", json::repr(kind));
   }

   int index = place_of(exits_, name);

   if (index < 0)
   {
      refuse(where, ": unknown exit ", json::repr(name), " (declare it in 'exits')");
   }

   return sequence_format::kExitFlag | index;
}

int SequenceCompiler::condition(const json::Value& name, const std::string& where) const
{
   int index = place_of(conditions_, name);

   if (index < 0)
   {
      refuse(where, ": unknown condition ", json::repr(name), " (declare it in 'conditions')");
   }

   return index + 1;
}

// -- stages -----------------------------------------------------------------------------------------------------------

void SequenceCompiler::compile_stage(const json::Object& stage)
{
   std::string where = message("stage ", json::repr(stage.get("name")));
   check(stage, kStageKeys, where + ": unknown keys");
   json::Value exits = stage.get("on", json::Object());
   std::string on_place = where + " on";
   const json::Object& on = object_of(exits, on_place);
   check(on, kOnKeys, where + ": unknown 'on' keys");
   SequenceStage made{};
   made.name = json::words(stage.get("name"));

   if (const json::Array* flags = stage.array("flags"))
   {
      for (const json::Value& value : *flags)
      {
         auto flag = sequence_format::stage_flags().find(value.text() != nullptr ? *value.text() : "");

         if (flag == sequence_format::stage_flags().end())
         {
            refuse(where, ": unknown flag ", json::repr(value));
         }

         made.flags |= flag->second;
      }
   }

   json::Value listed = stage.get("tracks");
   const json::Array given = listed.array() != nullptr ? *listed.array() : json::Array();

   if (given.empty() || count_of(given) > Limits::kTracks)
   {
      refuse(where, ": 1..", Limits::kTracks, " tracks required");
   }

   made.first_track = count_of(tracks_);
   made.track_count = count_of(given);

   for (const json::Value& track : given)
   {
      Commands commands = compile_track(track, message(where, " track ", count_of(tracks_) - made.first_track));
      tracks_.push_back(count_of(commands_));
      commands_.insert(commands_.end(), commands.begin(), commands.end());
   }

   made.skip = sequence_values::keys(stage.get("skip"), where);
   made.timeout = static_cast<int>(sequence_values::unsigned_number(stage.get("timeout", 0), sequence_format::kWordBits,
                                                                    where, "timeout"));
   check_exits(on, made, where);
   read_fast_forward(stage.get("fast_forward"), made, where);
   read_combos(stage, made, where);

   std::ranges::transform(kExits, made.targets.begin(), [&](const char* exit) { return target(on.get(exit), where); });
   bool has_exit = std::ranges::any_of(made.targets, [](int to) { return to != sequence_format::kNoTarget; });

   if (made.combo_count == 0 && !has_exit)
   {
      warnings_.push_back(where + ": stage has no exit (relies on goto commands)");
   }

   stages_.push_back(made);
}

void SequenceCompiler::check_exits(const json::Object& on, const SequenceStage& stage, const std::string& where)
{
   bool exits_with_song = (stage.flags & sequence_format::kExitOnSongEnd) != 0;

   if (stage.skip != 0 && !on.contains("skip"))
   {
      refuse(where, ": 'skip' keys set but no on.skip target");
   }

   if (stage.timeout != 0 && !on.contains("timeout"))
   {
      refuse(where, ": 'timeout' set but no on.timeout target");
   }

   if (exits_with_song && !on.contains("song_end"))
   {
      refuse(where, ": exit_on_song_end needs an on.song_end target");
   }

   if (on.contains("song_end") && !exits_with_song)
   {
      warnings_.push_back(where + ": on.song_end ignored without the exit_on_song_end flag");
   }
}

void SequenceCompiler::read_fast_forward(const json::Value& value, SequenceStage& stage, const std::string& where) const
{
   if (value.is_null())
   {
      return;
   }

   std::string place = where + " fast_forward";
   const json::Object& fields = object_of(value, place);
   check(fields, kFastForwardKeys, where + ": unknown fast_forward keys");
   stage.fast_keys = sequence_values::keys(fields.get("keys"), where);
   stage.fast_speed = static_cast<int>(sequence_values::unsigned_number(fields.get("speed", kDefaultSpeed),
                                                                        sequence_format::kByteBits, where, "speed"));
   bool is_speed = stage.fast_speed >= sequence_format::kMinSpeed && stage.fast_speed <= sequence_format::kMaxSpeed;

   if (stage.fast_keys == 0 || !is_speed)
   {
      refuse(where, ": fast_forward needs keys and a speed of ", sequence_format::kMinSpeed, "..",
             sequence_format::kMaxSpeed);
   }

   stage.fast_condition = fields.get("cond").is_null() ? 0 : condition(fields.get("cond"), where);
}

void SequenceCompiler::read_combos(const json::Object& fields, SequenceStage& stage, const std::string& where)
{
   std::vector<SequenceCombo> own;

   if (const json::Array* listed = fields.array("combos"))
   {
      for (const json::Value& value : *listed)
      {
         own.push_back(combo(value, message(where, " combo ", own.size())));
      }
   }

   for (size_t later = 0; later < own.size(); later++)
   {
      for (size_t i = 0; i < later; i++)
      {
         if (own[i].shadows(own[later]))
         {
            refuse(where, ": combo ", later, " can never fire (shadowed by combo ", i,
                   "; list more specific combos first)");
         }
      }
   }

   if (count_of(combos_) + count_of(own) > sequence_format::kMaxCombos)
   {
      refuse("more than ", sequence_format::kMaxCombos, " combos in total");
   }

   stage.first_combo = count_of(combos_);
   stage.combo_count = count_of(own);
   combos_.insert(combos_.end(), own.begin(), own.end());
}

SequenceCombo SequenceCompiler::combo(const json::Value& value, const std::string& where)
{
   const json::Object& fields = object_of(value, where);
   check(fields, kComboKeys, where + ": unknown keys");
   int held = sequence_values::keys(fields.get("held"), where);
   int pressed = sequence_values::keys(fields.get("pressed"), where);

   if (held == 0 && pressed == 0)
   {
      refuse(where, ": combo needs 'held' and/or 'pressed' keys");
   }

   int needs = fields.get("cond").is_null() ? 0 : condition(fields.get("cond"), where);
   return {held, pressed, target(fields.get("to"), where), needs};
}

} // namespace jasper
