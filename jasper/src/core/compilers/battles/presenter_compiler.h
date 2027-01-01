/// @file
/// Compiles presenters: the characters that stand at a battle's sides.
#pragma once

#include <array>
#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/source_lines.h"

namespace jasper::battles
{

/// How a presenter comes or goes.
struct PresenterMotion
{
   int style;                       ///< A place in the motions.
   int frames;
   int edge;                        ///< A place in the edges.
   bool after_intro;
   std::optional<Lines> sequence;   ///< The source of its sequence.
   std::string symbol;              ///< What the sequence is called there.
};

struct PresenterInfo
{
   std::string name;
   uint32_t sprite;
   int x;
   int y;
   PresenterMotion enter;
   PresenterMotion exit;
   int flags;
   std::vector<std::optional<Codes>> texts;
};

class PresenterCompiler
{
public:
   static constexpr int kDefaultFrames = 24;
   static constexpr const char* kStay = "stay";
   static constexpr const char* kSequence = "sequence";

   static const std::vector<std::string>& motions();
   static const std::vector<std::string>& edges();
   static const std::vector<std::string>& exit_when();
   static const std::vector<std::string>& texts();

   /// @param folder  the battle's folder, where sequences are looked for
   /// @param files   the files that were read; the sequences are added
   PresenterCompiler(std::filesystem::path folder, const CodePage& page, std::vector<std::filesystem::path>& files,
                     const BattleTexts& texts);

   std::vector<PresenterInfo> compile(const json::Array& entries, const std::string& where);

private:
   PresenterInfo compile(const json::Value& value, size_t index, const std::string& place);
   PresenterMotion motion(const json::Value& value, bool is_enter, const std::string& place,
                          const std::string& symbol);
   Lines sequence(const json::Value& value, const std::string& symbol, const std::string& place);

   std::filesystem::path folder_;
   const CodePage& page_;
   std::vector<std::filesystem::path>& files_;
   const BattleTexts& texts_;
};

} // namespace jasper::battles
