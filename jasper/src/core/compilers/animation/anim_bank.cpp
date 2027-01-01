/// @file
/// See anim_bank.h.
#include "compilers/animation/anim_bank.h"

#include <algorithm>
#include <set>

#include "compilers/manifests.h"
#include "json/json_text.h"

namespace jasper
{

namespace
{

using manifests::refuse;
using namespace anim_format;

constexpr std::string_view kKindLetters = "TKSCD";
constexpr int kByteBits = 8;

uint32_t half(const std::vector<uint8_t>& data, size_t at)
{
   return data[at] | static_cast<uint32_t>(data[at + 1]) << kByteBits;
}

uint32_t word(const std::vector<uint8_t>& data, size_t at)
{
   constexpr int kHalfBits = 16;
   return half(data, at) | half(data, at + kHalf) << kHalfBits;
}

/// A number in hexadecimal without leading zeros.
std::string hex(int number)
{
   std::string digits = lowered(hex_text(static_cast<uint32_t>(number))).substr(kHalf);
   digits.erase(0, std::min(digits.find_first_not_of('0'), digits.size() - 1));
   return "0x" + digits;
}

/// Takes the sections of a bank apart.
class BankReader
{
public:
   explicit BankReader(const std::vector<uint8_t>& data) : data_(data)
   {
   }

   AnimBank read()
   {
      constexpr size_t kScriptBytes = 8;
      constexpr size_t kSymbolBytes = 8;
      constexpr size_t kOpcodeBytes = 12;
      check_header();
      std::vector<std::vector<uint8_t>> scripts = rows(Scripts, kScriptBytes);
      std::vector<std::vector<uint8_t>> symbols = rows(Symbols, kSymbolBytes);
      std::vector<std::vector<uint8_t>> opcodes = rows(Opcodes, kOpcodeBytes);
      AnimBank bank;
      bank.code = section(offset(kCodeField), offset(kCodeSizeField));
      strings_ = section(offset(kStringsField), offset(kStringsSizeField));
      bank.is_indexed = (half(data_, kWord + kHalf) & kFlagIndexed) != 0;

      for (const std::vector<uint8_t>& row : scripts)
      {
         bank.scripts.push_back({text(word(row, kWord)), word(row, 0)});
      }

      for (const std::vector<uint8_t>& row : symbols)
      {
         bank.symbols.push_back({row[0], static_cast<int>(half(row, kHalf)), text(word(row, kWord))});
      }

      for (const std::vector<uint8_t>& row : opcodes)
      {
         bank.opcodes[row[0]] = {text(word(row, kWord)), text(word(row, kWord + kWord))};
      }

      return bank;
   }

private:
   /// The offsets and sizes in the header, by their places.
   static constexpr size_t kCodeField = 3;
   static constexpr size_t kCodeSizeField = 4;
   static constexpr size_t kStringsField = 5;
   static constexpr size_t kStringsSizeField = 6;

   void check_header() const
   {
      if (data_.size() < kHeaderBytes)
      {
         refuse("shorter than the header");
      }

      if (word(data_, 0) != kMagic)
      {
         refuse("not an animation bank (magic)");
      }

      if (uint32_t version = half(data_, kWord); version != kVersion)
      {
         refuse("version ", size_t{version}, ", this tool reads ", kVersion);
      }
   }

   size_t offset(size_t field) const
   {
      constexpr size_t kOffsets = 16;
      return word(data_, kOffsets + field * kWord);
   }

   std::vector<uint8_t> section(size_t at, size_t size) const
   {
      if (at % kAlign != 0 || at + size > data_.size())
      {
         refuse("section at ", at, " (", size, " bytes) misaligned or past the bank");
      }

      auto first = data_.begin() + static_cast<std::ptrdiff_t>(at);
      return {first, first + static_cast<std::ptrdiff_t>(size)};
   }

   std::vector<std::vector<uint8_t>> rows(size_t field, size_t size) const
   {
      constexpr size_t kCounts = 8;
      size_t count = half(data_, kCounts + field * kHalf);
      std::vector<uint8_t> table = section(offset(field), count * size);
      std::vector<std::vector<uint8_t>> made;

      for (auto row = table.begin(); row != table.end(); row += static_cast<std::ptrdiff_t>(size))
      {
         made.emplace_back(row, row + static_cast<std::ptrdiff_t>(size));
      }

      return made;
   }

   std::string text(uint32_t at) const
   {
      constexpr uint32_t kNoName = 0xFFFFFFFF;
      constexpr uint8_t kPastAscii = 0x80;

      if (at == kNoName)
      {
         return "";
      }

      auto first = strings_.begin() + static_cast<std::ptrdiff_t>(std::min<size_t>(at, strings_.size()));
      auto last = std::find(first, strings_.end(), 0);

      if (last == strings_.end())
      {
         refuse("string offset ", size_t{at}, " past the strings");
      }

      if (std::any_of(first, last, [](uint8_t c) { return c >= kPastAscii; }))
      {
         refuse("a name has other characters than ASCII");
      }

      return {first, last};
   }

   const std::vector<uint8_t>& data_;
   std::vector<uint8_t> strings_;
};

std::vector<int> read_list(const std::vector<uint8_t>& code, int address, size_t& at)
{
   if (at >= code.size())
   {
      refuse("argument list past the code at ", address);
   }

   size_t count = code[at++];

   if (count > AnimBank::kMaxArguments || at + count * kHalf > code.size())
   {
      refuse("bad argument list at ", address);
   }

   std::vector<int> values;

   for (size_t i = 0; i < count; i++, at += kHalf)
   {
      values.push_back(static_cast<int16_t>(half(code, at)));
   }

   return values;
}

int64_t read_number(const std::vector<uint8_t>& code, char letter, size_t at)
{
   switch (letter)
   {
   case 'b':
      return code[at];

   case 'c':
      return static_cast<int8_t>(code[at]);

   case 's':
      return static_cast<int16_t>(half(code, at));

   case 'w':
   case AnimBank::kAddress:
      return word(code, at);

   default:
      return half(code, at);
   }
}

/// What is wrong with an operand, or empty.
std::string problem_of(const AnimBank& bank, const AnimCommand& command, char letter, int64_t value,
                       const std::set<int64_t>& starts)
{
   std::string where = message(command.signature.name, " at ", command.address, ": ");

   if (letter == AnimBank::kAddress && !starts.contains(value))
   {
      return message(where, "address ", value, " is not on a command");
   }

   int kind = AnimBank::kind_of(letter);

   if (kind < 0)
   {
      return "";
   }

   if (value >= static_cast<int64_t>(bank.symbols.size()))
   {
      return message(where, "symbol ", value, " past the symbol table");
   }

   bool is_right = bank.symbols[static_cast<size_t>(value)].kind == kind;
   return is_right ? "" : message(where, "symbol ", value, " is not a ", AnimBank::kind_name(kind));
}

} // namespace

const std::vector<std::string>& AnimBank::kinds()
{
   static const std::vector<std::string> kKinds = {"template", "task", "sound_task", "callback", "data"};
   return kKinds;
}

const std::string& AnimBank::kind_name(int kind)
{
   if (kind >= static_cast<int>(kinds().size()))
   {
      refuse("unknown symbol kind ", kind);
   }

   return kinds()[static_cast<size_t>(kind)];
}

int AnimBank::kind_of(char letter)
{
   size_t place = kKindLetters.find(letter);
   return place != std::string_view::npos ? static_cast<int>(place) : -1;
}

const std::vector<AnimSignature>& AnimBank::generic_commands()
{
   static const std::vector<AnimSignature> kCommands = {
      {"end", ""},
      {"delay", "b"},
      {"wait_visual", ""},
      {"wait_sound", ""},
      {"jump", "a"},
      {"call", "a"},
      {"return", ""},
      {"set_arg", "bs"},
      {"jump_if_arg_eq", "bsa"},
      {"create_sprite", "Tbv"},
      {"create_task", "Kbv"},
      {"create_sound_task", "Sbv"},
      {"load_gfx", "h"},
      {"unload_gfx", "h"},
      {"play_se", "hc"},
      {"set_blend", "bbbbb"},
      {"blend_off", ""},
      {"bg_show", "bb"},
      {"bg_scroll", "bss"},
      {"nop", ""},
   };
   return kCommands;
}

int AnimBank::size_of(char letter)
{
   switch (letter)
   {
   case 'b':
   case 'c':
      return 1;

   case 'h':
   case 's':
      return kHalf;

   case 'w':
   case kAddress:
      return kWord;

   default:
      return kind_of(letter) >= 0 ? kHalf : 0;
   }
}

AnimBank AnimBank::read(const std::vector<uint8_t>& data)
{
   return BankReader(data).read();
}

const AnimSignature* AnimBank::command_of(int op) const
{
   if (static_cast<size_t>(op) < generic_commands().size())
   {
      return &generic_commands()[static_cast<size_t>(op)];
   }

   auto found = opcodes.find(op);
   return found != opcodes.end() ? &found->second : nullptr;
}

AnimCommand AnimBank::decode(int64_t address) const
{
   if (address < 0 || address >= static_cast<int64_t>(code.size()))
   {
      refuse("address ", address, " past the code");
   }

   AnimCommand command = {static_cast<int>(address), code[static_cast<size_t>(address)], {}, {}, 0};
   const AnimSignature* signature = command_of(command.op);

   if (signature == nullptr)
   {
      refuse("unknown opcode ", hex(command.op), " at ", address);
   }

   command.signature = *signature;
   size_t at = static_cast<size_t>(address) + 1;

   for (char letter : signature->letters)
   {
      if (letter == kArguments)
      {
         command.operands.push_back({0, read_list(code, command.address, at)});
         continue;
      }

      auto size = static_cast<size_t>(size_of(letter));

      if (size == 0)
      {
         refuse("opcode ", hex(command.op), " has unknown operand letter ", json::repr(std::string(1, letter)));
      }

      if (at + size > code.size())
      {
         refuse("command at ", address, " runs past the code");
      }

      command.operands.push_back({read_number(code, letter, at)});
      at += size;
   }

   command.size = static_cast<int>(at) - command.address;
   return command;
}

std::vector<AnimCommand> AnimBank::commands() const
{
   std::vector<AnimCommand> found;

   for (size_t at = 0; at < code.size(); at += static_cast<size_t>(found.back().size))
   {
      found.push_back(decode(static_cast<int64_t>(at)));
   }

   return found;
}

std::vector<std::string> AnimBank::problems() const
{
   std::vector<AnimCommand> decoded;

   try
   {
      decoded = commands();
   }
   catch (const ManifestError& e)
   {
      return {e.what()};
   }

   std::set<int64_t> starts;
   std::vector<std::string> found;
   std::ranges::transform(decoded, std::inserter(starts, starts.end()), &AnimCommand::address);

   for (const AnimScript& script : scripts)
   {
      if (!starts.contains(script.address))
      {
         found.push_back(message("script ", json::repr(script.name), " starts at ", size_t{script.address},
                                 ", not on a command"));
      }
   }

   for (const AnimCommand& command : decoded)
   {
      for (size_t i = 0; i < command.operands.size(); i++)
      {
         std::string problem = problem_of(*this, command, command.signature.letters[i], command.operands[i].value,
                                          starts);

         if (!problem.empty())
         {
            found.push_back(std::move(problem));
         }
      }
   }

   for (size_t i = 0; is_indexed && i < symbols.size(); i++)
   {
      if (symbols[i].index == kUnbound)
      {
         found.push_back(message("indexed bank: symbol ", i, " (", kind_name(symbols[i].kind), " ",
                                 json::repr(symbols[i].name), ") has no index"));
      }
   }

   return found;
}

} // namespace jasper
