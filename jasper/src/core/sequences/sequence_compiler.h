/// @file
/// Compiles a sequence manifest: cutscenes, title screens and location previews (the engine's
/// tools/sequence_compiler.py).
#pragma once

#include <array>
#include <cstdint>
#include <set>
#include <string>
#include <vector>

#include "game_text/code_page.h"
#include "json/value.h"
#include "sequences/sequence_format.h"

namespace jasper
{

/// A command of a sequence as the engine runs it.
struct SequenceCommand
{
   using Operation = sequence_format::Operation;

   Operation operation;
   int64_t a = 0;
   int64_t b = 0;
   int64_t c = 0;

   /// Whether it makes its track wait.
   bool waits() const;
};

/// Keys that lead to another stage.
struct SequenceCombo
{
   int held;
   int pressed;
   int target;
   int condition;

   /// Whether it fires whenever a later one would, so the later one never does.
   bool shadows(const SequenceCombo& later) const;
};

/// A stage: tracks that run together until one of its exits is taken.
struct SequenceStage
{
   int first_track;
   int track_count;
   int flags;
   int skip;
   int timeout;

   static constexpr size_t kTargets = 4;

   /// Where it goes when it is done, skipped, timed out, and when its song ends.
   std::array<int, kTargets> targets;
   int first_combo;
   int combo_count;
   int fast_keys;
   int fast_speed;
   int fast_condition;
   std::string name;
};

class SequenceCompiler
{
public:
   /// What the console's build allows a sequence.
   struct Limits
   {
      static constexpr int kTracks = 8;
      static constexpr int kSprites = 16;
      static constexpr int kAffineSprites = 4;
   };

   /// Compiles a manifest; throws ManifestError.
   /// @param page  the game's code page, whose font has to fit where texts go; null when it is not known
   SequenceCompiler(const json::Value& manifest, const CodePage* page);

   /// The commands of every track, one track after another.
   const std::vector<SequenceCommand>& commands() const;

   /// Each track's first command.
   const std::vector<int>& tracks() const;
   const std::vector<SequenceStage>& stages() const;
   const std::vector<SequenceCombo>& combos() const;

   /// The first stage's index.
   int start() const;

   /// The sequence's own name.
   const std::string& id() const;

   /// @name Names the game gives a meaning
   ///@{
   std::vector<std::string> exits() const;
   std::vector<std::string> conditions() const;
   std::vector<std::string> lists() const;
   ///@}

   /// What looks wrong but still compiles.
   const std::vector<std::string>& warnings() const;

private:
   using Names = std::vector<json::Value>;
   using Commands = std::vector<SequenceCommand>;

   /// @name Names, in sequence_compiler.cpp
   ///@{
   static Names read_names(const json::Object& fields, const std::string& key, int most);
   void read_macros(const json::Object& fields);
   void read_stages(const json::Object& fields);
   int stage_index(const json::Value& name) const;
   int target(const json::Value& value, const std::string& where);
   int condition(const json::Value& name, const std::string& where) const;
   ///@}

   /// @name Stages, in sequence_compiler.cpp
   ///@{
   void compile_stage(const json::Object& stage);
   void check_exits(const json::Object& on, const SequenceStage& stage, const std::string& where);
   void read_fast_forward(const json::Value& value, SequenceStage& stage, const std::string& where) const;
   void read_combos(const json::Object& fields, SequenceStage& stage, const std::string& where);
   SequenceCombo combo(const json::Value& value, const std::string& where);
   ///@}

   /// @name Tracks, in sequence_tracks.cpp
   ///@{

   /// A track with its macros written out. Labels inside a macro belong to that one use of it.
   std::vector<json::Value> expanded(const json::Array& track, const std::string& where, int depth = 0);
   std::vector<json::Value> macro_body(const json::Object& call, const std::string& where);
   Commands compile_track(const json::Value& value, const std::string& where);
   ///@}

   /// @name Commands, in sequence_commands.cpp
   ///@{
   class Writer;

   /// A manifest's command as the engine's.
   Commands encoded(const std::string& name, const json::Object& command, const std::string& where);
   ///@}

   const CodePage* page_;
   std::string id_;
   std::vector<const json::Object*> sources_;
   json::Object manifest_;
   json::Object macros_;
   Names exits_;
   Names conditions_;
   Names lists_;
   std::set<int> referenced_;   ///< The stages something leads to.
   int expansions_ = 0;         ///< Macros written out so far.

   Commands commands_;
   std::vector<int> tracks_;
   std::vector<SequenceStage> stages_;
   std::vector<SequenceCombo> combos_;
   int start_ = 0;
   std::vector<std::string> warnings_;
};

} // namespace jasper
