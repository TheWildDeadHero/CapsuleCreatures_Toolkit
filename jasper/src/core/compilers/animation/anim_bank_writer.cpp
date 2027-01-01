/// @file
/// See anim_bank_writer.h.
#include "compilers/animation/anim_bank_writer.h"

#include <algorithm>
#include <limits>
#include <set>

#include "compilers/manifests.h"
#include "json/json_text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

using manifests::refuse;
using namespace anim_format;

constexpr std::string_view kLetters = "bchswaTKSCDv";
constexpr int kHalfBits = 16;
constexpr int64_t kMostHalf = std::numeric_limits<uint16_t>::max();

/// The opcode of a generic command, or -1.
int generic_opcode(const std::string& name)
{
   const std::vector<AnimSignature>& commands = AnimBank::generic_commands();
   auto found = std::ranges::find(commands, name, &AnimSignature::name);
   return found != commands.end() ? static_cast<int>(found - commands.begin()) : -1;
}

/// A number as Python's hex() writes it.
std::string hex(int64_t number)
{
   constexpr int kDigitBits = 4;
   constexpr uint64_t kDigitMask = 0xF;
   uint64_t rest = number < 0 ? 0 - static_cast<uint64_t>(number) : static_cast<uint64_t>(number);
   std::string digits;

   do
   {
      digits.insert(digits.begin(), "0123456789abcdef"[rest & kDigitMask]);
      rest >>= kDigitBits;
   }
   while (rest != 0);

   return message(number < 0 ? "-0x" : "0x", digits);
}

/// Writes a number's low bytes, the lowest first.
void put(std::vector<uint8_t>& into, size_t at, uint64_t number, size_t bytes)
{
   constexpr int kByteBits = 8;

   for (size_t i = 0; i < bytes; i++, number >>= kByteBits)
   {
      into[at + i] = static_cast<uint8_t>(number);
   }
}

void add_word(std::vector<uint8_t>& into, uint32_t word)
{
   into.resize(into.size() + kWord);
   put(into, into.size() - kWord, word, kWord);
}

/// The texts of a bank, each once.
class StringTable
{
public:
   std::vector<uint8_t> bytes;

   uint32_t place_of(const std::string& text)
   {
      constexpr unsigned char kPastAscii = 0x80;
      auto [found, is_new] = places_.try_emplace(text, static_cast<uint32_t>(bytes.size()));

      if (is_new)
      {
         if (std::ranges::any_of(text, [](char c) { return static_cast<unsigned char>(c) >= kPastAscii; }))
         {
            refuse(json::repr(text), " has other characters than ASCII");
         }

         bytes.insert(bytes.end(), text.begin(), text.end());
         bytes.push_back(0);
      }

      return found->second;
   }

private:
   std::map<std::string, uint32_t> places_;
};

} // namespace

int AnimBankWriter::symbol(int kind, const std::string& name, std::optional<int64_t> index)
{
   auto found = symbol_places_.find({kind, name});

   if (found == symbol_places_.end())
   {
      if (symbols_.size() > static_cast<size_t>(kMostHalf))
      {
         refuse("too many symbols");
      }

      found = symbol_places_.emplace(std::pair(kind, name), static_cast<int>(symbols_.size())).first;
      symbols_.push_back({kind, name, {}});
   }

   Symbol& symbol = symbols_[static_cast<size_t>(found->second)];

   if (index)
   {
      if (symbol.index && symbol.index != index)
      {
         refuse("symbol ", json::repr(name), " given two indices (", *symbol.index, ", ", *index, ")");
      }

      symbol.index = index;
   }

   return found->second;
}

void AnimBankWriter::opcode(int64_t op, const AnimSignature& signature)
{
   if (op < AnimBank::kFirstGameOpcode || op > AnimBank::kLastOpcode)
   {
      refuse("game opcode ", hex(op), " outside ", hex(AnimBank::kFirstGameOpcode), "-", hex(AnimBank::kLastOpcode));
   }

   if (generic_opcode(signature.name) >= 0)
   {
      refuse("game opcode name ", json::repr(signature.name), " is a generic command's");
   }

   for (uint32_t point : code_points(signature.letters))
   {
      std::string letter = text_of(CodePoints{point});

      if (kLetters.find(letter) == std::string_view::npos)
      {
         refuse("unknown operand letter ", json::repr(letter), " in signature ", json::repr(signature.letters));
      }
   }

   auto number = static_cast<int>(op);
   auto known = opcodes_.find(number);

   if (known != opcodes_.end() && known->second != signature)
   {
      refuse("opcode ", hex(op), " declared twice");
   }

   opcodes_[number] = signature;
   opcode_names_[signature.name] = number;
}

void AnimBankWriter::label(const std::string& name)
{
   if (!labels_.try_emplace(name, code_.size()).second)
   {
      refuse("label ", json::repr(name), " defined twice");
   }
}

void AnimBankWriter::script(const std::string& name, const std::optional<std::string>& label)
{
   if (!label && !labels_.contains(name))
   {
      this->label(name);
   }

   if (scripts_.size() >= static_cast<size_t>(kMostHalf))
   {
      refuse("too many scripts");
   }

   scripts_.push_back({name, label.value_or(name)});
}

std::pair<int, std::string> AnimBankWriter::signature_of(const std::string& command) const
{
   if (int op = generic_opcode(command); op >= 0)
   {
      return {op, AnimBank::generic_commands()[static_cast<size_t>(op)].letters};
   }

   auto found = opcode_names_.find(command);

   if (found == opcode_names_.end())
   {
      refuse("unknown command ", json::repr(command));
   }

   return {found->second, opcodes_.at(found->second).letters};
}

void AnimBankWriter::begin(int op)
{
   code_.push_back(static_cast<uint8_t>(op));
}

void AnimBankWriter::add_list(const std::vector<int64_t>& values)
{
   if (values.size() > AnimBank::kMaxArguments)
   {
      std::vector<std::string> texts;
      std::ranges::transform(values, std::back_inserter(texts), [](int64_t value) { return to_text(value); });
      refuse("argument list must be a list of at most ", AnimBank::kMaxArguments, " values, got [", join(texts, ", "),
             "]");
   }

   code_.push_back(static_cast<uint8_t>(values.size()));

   for (int64_t value : values)
   {
      add_number('s', value);
   }
}

void AnimBankWriter::add_label(const std::string& name)
{
   addresses_.push_back({code_.size(), name});
   code_.resize(code_.size() + kWord);
}

void AnimBankWriter::add_number(char letter, int64_t value)
{
   auto check = [&](int64_t low, int64_t high)
   {
      if (value < low || value > high)
      {
         refuse("value ", value, " outside ", low, "..", high);
      }
   };

   switch (letter)
   {
   case 'b':
      check(0, std::numeric_limits<uint8_t>::max());
      break;

   case 'c':
      check(std::numeric_limits<int8_t>::min(), std::numeric_limits<int8_t>::max());
      break;

   case 's':
      check(std::numeric_limits<int16_t>::min(), std::numeric_limits<int16_t>::max());
      break;

   case 'w':
   case AnimBank::kAddress:
      check(0, std::numeric_limits<uint32_t>::max());
      break;

   default:
      check(0, kMostHalf);
      break;
   }

   auto bytes = static_cast<size_t>(AnimBank::size_of(letter));
   code_.resize(code_.size() + bytes);
   put(code_, code_.size() - bytes, static_cast<uint64_t>(value), bytes);
}

std::vector<uint8_t> AnimBankWriter::build(bool is_indexed)
{
   std::array<std::vector<uint8_t>, kSections> sections;
   StringTable strings;
   sections[Code] = code_;

   for (const LabelUse& use : addresses_)
   {
      auto target = labels_.find(use.label);

      if (target == labels_.end())
      {
         refuse("undefined label ", json::repr(use.label));
      }

      put(sections[Code], use.place, target->second, kWord);
   }

   if (is_indexed)
   {
      give_indices();
   }

   for (const Script& script : scripts_)
   {
      auto start = labels_.find(script.label);

      if (start == labels_.end())
      {
         refuse("script ", json::repr(script.name), " starts at undefined label ", json::repr(script.label));
      }

      add_word(sections[Scripts], static_cast<uint32_t>(start->second));
      add_word(sections[Scripts], strings.place_of(script.name));
   }

   for (const Symbol& symbol : symbols_)
   {
      int64_t index = symbol.index.value_or(AnimBank::kUnbound);

      if (index < 0 || index > kMostHalf)
      {
         refuse("symbol ", json::repr(symbol.name), ": index ", index, " is no 16-bit number");
      }

      add_word(sections[Symbols], static_cast<uint32_t>(symbol.kind) | static_cast<uint32_t>(index) << kHalfBits);
      add_word(sections[Symbols], strings.place_of(symbol.name));
   }

   for (const auto& [op, signature] : opcodes_)
   {
      add_word(sections[Opcodes], static_cast<uint32_t>(op));
      add_word(sections[Opcodes], strings.place_of(signature.name));
      add_word(sections[Opcodes], strings.place_of(signature.letters));
   }

   sections[Strings] = std::move(strings.bytes);
   std::vector<uint8_t> body;
   std::array<uint32_t, kSections> places{};

   for (size_t i = 0; i < sections.size(); i++)
   {
      places[i] = static_cast<uint32_t>(kHeaderBytes + body.size());
      body.insert(body.end(), sections[i].begin(), sections[i].end());
      body.resize((body.size() + kAlign - 1) / kAlign * kAlign);
   }

   std::vector<uint8_t> bank;
   uint32_t flags = is_indexed ? kFlagIndexed : 0;
   add_word(bank, kMagic);
   add_word(bank, kVersion | flags << kHalfBits);
   add_word(bank, static_cast<uint32_t>(scripts_.size()) | static_cast<uint32_t>(symbols_.size()) << kHalfBits);
   add_word(bank, static_cast<uint32_t>(opcodes_.size()));
   add_word(bank, places[Scripts]);
   add_word(bank, places[Symbols]);
   add_word(bank, places[Opcodes]);
   add_word(bank, places[Code]);
   add_word(bank, static_cast<uint32_t>(sections[Code].size()));
   add_word(bank, places[Strings]);
   add_word(bank, static_cast<uint32_t>(sections[Strings].size()));
   bank.insert(bank.end(), body.begin(), body.end());
   return bank;
}

void AnimBankWriter::give_indices()
{
   std::map<int, std::set<int64_t>> taken;
   std::map<int, int64_t> free;

   for (const Symbol& symbol : symbols_)
   {
      if (symbol.index)
      {
         taken[symbol.kind].insert(*symbol.index);
      }
   }

   for (Symbol& symbol : symbols_)
   {
      if (!symbol.index)
      {
         int64_t& next = free[symbol.kind];

         while (!taken[symbol.kind].insert(next).second)
         {
            next++;
         }

         symbol.index = next;
      }
   }
}

} // namespace jasper
