/// @file
/// A bank of animation scripts, as the engine's script player reads it (the engine's tools/anim_bank.py).
#pragma once

#include <array>
#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

namespace jasper
{

/// What a bank refers to by name.
struct AnimSymbol
{
   int kind;           ///< A place in AnimBank::kinds().
   int index;          ///< The game's number for it, or AnimBank::kUnbound.
   std::string name;
};

/// A command's operand.
struct AnimOperand
{
   int64_t value = 0;                            ///< Its number (a symbol's place, an address, ...).
   std::optional<std::vector<int>> list = {};    ///< The numbers, when it is an argument list.
};

/// The name of a command, and a letter for each of its operands.
struct AnimSignature
{
   std::string name;
   std::string letters;

   bool operator==(const AnimSignature&) const = default;
};

/// A decoded command.
struct AnimCommand
{
   int address;   ///< Where it stands in the code.
   int op;
   AnimSignature signature;
   std::vector<AnimOperand> operands;
   int size;      ///< Its bytes.
};

/// A script's place in the code.
struct AnimScript
{
   std::string name;
   uint32_t address;
};

struct AnimBank
{
   static constexpr int kFirstGameOpcode = 0x40;   ///< The first opcode a game may use for a command of its own.
   static constexpr int kLastOpcode = 0xFF;
   static constexpr int kUnbound = 0xFFFF;         ///< The number of a symbol found by its name when the game runs.
   static constexpr int kMaxArguments = 8;         ///< Most entries of an argument list.
   static constexpr char kArguments = 'v';         ///< The letter of an argument list.
   static constexpr char kAddress = 'a';           ///< The letter of an address in the code.

   bool is_indexed = false;   ///< Whether every symbol has the game's number.
   std::vector<AnimScript> scripts;
   std::vector<AnimSymbol> symbols;
   std::map<int, AnimSignature> opcodes;   ///< The game's own commands.
   std::vector<uint8_t> code;

   /// The kinds of symbols.
   static const std::vector<std::string>& kinds();

   /// The name of a kind; throws ManifestError when there is none.
   static const std::string& kind_name(int kind);

   /// The kind of symbol a letter stands for, or -1.
   static int kind_of(char letter);

   /// The generic commands; an opcode is a place in this list.
   static const std::vector<AnimSignature>& generic_commands();

   /// Bytes of an operand, or 0 for an unknown letter.
   static int size_of(char letter);

   /// Reads a bank; throws ManifestError when it is damaged or none.
   static AnimBank read(const std::vector<uint8_t>& data);

   /// An opcode's command, or null when the bank does not know it.
   const AnimSignature* command_of(int op) const;

   /// Decodes the command at an address; throws ManifestError when there is none.
   AnimCommand decode(int64_t address) const;

   /// Every command, in the order of the code.
   std::vector<AnimCommand> commands() const;

   /// What is wrong with the bank.
   std::vector<std::string> problems() const;
};

/// How a bank is stored.
namespace anim_format
{

inline constexpr uint32_t kMagic = 0x4D4E4143;
inline constexpr int kVersion = 1;
inline constexpr size_t kHeaderBytes = 44;
inline constexpr int kFlagIndexed = 1;
inline constexpr size_t kAlign = 4;     ///< Of each section.
inline constexpr size_t kWord = 4;
inline constexpr size_t kHalf = 2;

/// The sections in their order.
enum Section
{
   Scripts,
   Symbols,
   Opcodes,
   Code,
   Strings,
   kSections,
};

} // namespace anim_format

} // namespace jasper
