/// @file
/// See anim_assembler.h.
#include "compilers/animation/anim_assembler.h"

#include <algorithm>
#include <functional>

#include "compilers/animation/anim_bank_writer.h"
#include "compilers/extensions/vm_manifest.h"
#include "compilers/manifests.h"
#include "json/json_text.h"

namespace jasper::anim_assembler
{

namespace
{

using manifests::refuse;
using Words = std::vector<std::string>;

constexpr char kComment = '#';
constexpr const char* kQuote = "\"";
constexpr const char* kIndexed = ".indexed";
constexpr const char* kBlanks = " \t\v\f\r\n";

/// A kind or a number, and a name.
constexpr size_t kPair = 2;

/// A text without some characters at its ends.
std::string stripped(const std::string& text, const char* characters)
{
   size_t first = text.find_first_not_of(characters);
   return first == std::string::npos ? "" : text.substr(first, text.find_last_not_of(characters) - first + 1);
}

/// The words of a line; a list in brackets or a text in quotes is one.
Words words_of(const std::string& line)
{
   Words words;

   for (size_t at = line.find_first_not_of(kBlanks); at != std::string::npos; at = line.find_first_not_of(kBlanks, at))
   {
      size_t end = std::string::npos;

      if (line[at] == '[' || line[at] == *kQuote)
      {
         end = line.find(line[at] == '[' ? ']' : *kQuote, at + 1);
      }

      end = end != std::string::npos ? end + 1 : std::min(line.find_first_of(kBlanks, at), line.size());
      words.push_back(line.substr(at, end - at));
      at = end;
   }

   return words;
}

int64_t number(const std::string& text)
{
   std::optional<int64_t> value = written_number(text);

   if (!value)
   {
      refuse("invalid literal for int() with base 0: ", json::repr(text));
   }

   return *value;
}

/// Whether a word is a plain number, not a label.
bool is_plain_number(const std::string& word)
{
   std::string digits = lowered(word.starts_with('-') ? word.substr(1) : word);
   bool is_hex = digits.starts_with("0x") && digits.size() > kPair;
   return !digits.empty() && (is_hex ? digits.find_first_not_of("0123456789abcdef", kPair)
                                     : digits.find_first_not_of("0123456789")) == std::string::npos;
}

/// Refuses too few or too many words, in the words of the engine's tool.
void check_count(const Words& words, size_t count, bool may_be_more)
{
   if (words.size() < count)
   {
      refuse("not enough values to unpack (expected ", may_be_more ? "at least " : "", count, ", got ", words.size(),
             ")");
   }

   if (words.size() > count && !may_be_more)
   {
      refuse("too many values to unpack (expected ", count, ")");
   }
}

/// The letter of a game's command's operand by its type in the manifest.
char letter_of(const std::string& type)
{
   static const std::map<std::string, char> kTypeLetters = {
      {"u8", 'b'}, {"s8", 'c'}, {"u16", 'h'}, {"s16", 's'}, {"u32", 'w'}, {"code", 'a'}, {"ref", 'w'},
      {"battler", 'b'}, {"string", 'h'}, {"template", 'T'}, {"task", 'K'}, {"sound_task", 'S'}, {"callback", 'C'},
      {"data", 'D'}, {"args", 'v'},
   };
   return kTypeLetters.at(type);
}

/// Declares the commands a game's manifests add to the animation scripts.
void add_manifests(AnimBankWriter& bank, const Words& files, const std::filesystem::path& folder)
{
   std::vector<std::string> paths;
   std::map<int, AnimSignature> commands;

   for (const std::string& file : files)
   {
      paths.push_back((folder / stripped(file, kQuote)).string());
   }

   try
   {
      for (const VmManifest& manifest : vm_manifest::read_all(paths))
      {
         for (const auto& [id, op] : manifest.ops)
         {
            if (manifest.key() == VmManifest::kAnim && id >= AnimBank::kFirstGameOpcode)
            {
               AnimSignature& signature = commands[id] = {op.name, ""};
               std::ranges::transform(op.operands, std::back_inserter(signature.letters),
                                      [](const VmOperand& operand) { return letter_of(operand.type); });
            }
         }
      }
   }
   catch (const StudioError& e)
   {
      throw ManifestError(e.what());
   }

   for (const auto& [op, signature] : commands)
   {
      bank.opcode(op, signature);
   }
}

void assemble_command(AnimBankWriter& bank, const std::string& name, const Words& words)
{
   auto [op, letters] = bank.signature_of(name);
   std::vector<std::function<void()>> operands;   // run once every word is understood

   for (size_t i = 0; i < std::min(letters.size(), words.size()); i++)
   {
      char letter = letters[i];
      const std::string& word = words[i];
      int kind = AnimBank::kind_of(letter);

      if (letter == AnimBank::kArguments)
      {
         std::string inner = trimmed(stripped(word, "[]"));
         std::vector<int64_t> values;

         for (const std::string& value : inner.empty() ? Words() : split(inner, ','))
         {
            values.push_back(number(trimmed(value)));
         }

         operands.emplace_back([&bank, values] { bank.add_list(values); });
      }
      else if (letter == AnimBank::kAddress && !is_plain_number(word))
      {
         operands.emplace_back([&bank, &word] { bank.add_label(word); });
      }
      else if (kind >= 0)
      {
         if (word.size() <= kPair || word[0] != letter || word[1] != ':')
         {
            refuse("operand ", json::repr(word), " must be ", std::string(1, letter), ":name");
         }

         operands.emplace_back([&bank, &word, letter, kind]
         {
            bank.add_number(letter, bank.symbol(kind, word.substr(kPair)));
         });
      }
      else
      {
         operands.emplace_back([&bank, letter, value = number(word)] { bank.add_number(letter, value); });
      }
   }

   if (words.size() != letters.size())
   {
      refuse(name, " takes ", letters.size(), " operands, got ", words.size());
   }

   bank.begin(op);

   for (const std::function<void()>& add : operands)
   {
      add();
   }
}

void assemble_line(AnimBankWriter& bank, const std::string& line, const std::filesystem::path& folder, Usage* usage)
{
   if (line.ends_with(':') && line.find(' ') == std::string::npos)
   {
      bank.label(line.substr(0, line.size() - 1));
      return;
   }

   Words rest = words_of(line);
   std::string head = rest.front();
   rest.erase(rest.begin());

   if (usage != nullptr && !head.starts_with('.'))
   {
      (*usage)[head]++;
   }

   if (head == ".manifest")
   {
      add_manifests(bank, rest, folder);
   }
   else if (head == ".opcode")
   {
      check_count(rest, kPair, true);
      bank.opcode(number(rest[0]), {rest[1], rest.size() > kPair ? stripped(rest[kPair], kQuote) : ""});
   }
   else if (head == ".symbol")
   {
      check_count(rest, kPair, true);
      std::optional<int64_t> index = rest.size() > kPair ? std::optional(number(rest[kPair])) : std::nullopt;
      int kind = index_of(AnimBank::kinds(), rest[0]);

      if (kind < 0)
      {
         refuse("tuple.index(x): x not in tuple");
      }

      bank.symbol(kind, rest[1], index);
   }
   else if (head == ".script")
   {
      if (rest.empty())
      {
         refuse("list index out of range");
      }

      bank.script(rest[0]);
   }
   else if (head == ".entry")
   {
      check_count(rest, kPair, false);
      bank.script(stripped(rest[0], kQuote), rest[1]);
   }
   else
   {
      assemble_command(bank, head, rest);
   }
}

} // namespace

std::vector<uint8_t> assemble(const std::string& text, const std::filesystem::path& folder, bool is_indexed,
                              Usage* usage)
{
   AnimBankWriter bank;
   std::vector<std::string> lines = lines_of(text);

   for (size_t i = 0; i < lines.size(); i++)
   {
      std::string line = trimmed(split_once(lines[i], kComment).first);

      if (line == kIndexed)
      {
         is_indexed = true;
      }
      else if (!line.empty())
      {
         try
         {
            assemble_line(bank, line, folder, usage);
         }
         catch (const ManifestError& e)
         {
            refuse("line ", i + 1, ": ", e.what());
         }
      }
   }

   return bank.build(is_indexed);
}

std::string disassemble(const AnimBank& bank)
{
   std::vector<AnimCommand> commands = bank.commands();
   std::map<int64_t, std::string> labels;
   auto add_place = [&](int64_t address) { labels.try_emplace(address, message("L_", address_digits(address))); };
   auto place = [&](int64_t address)
   {
      auto found = labels.find(address);
      return found != labels.end() ? found->second : to_text(address);
   };

   for (const AnimScript& script : bank.scripts)
   {
      add_place(script.address);
   }

   for (const AnimCommand& command : commands)
   {
      for (size_t i = 0; i < command.operands.size(); i++)
      {
         if (command.signature.letters[i] == AnimBank::kAddress)
         {
            add_place(command.operands[i].value);
         }
      }
   }

   std::vector<std::string> lines = {message("# animation bank: ", bank.scripts.size(), " scripts, ",
                                             bank.symbols.size(), " symbols, ", commands.size(), " commands")};

   for (const auto& [op, signature] : bank.opcodes)
   {
      lines.push_back(message(".opcode ", vm_manifest::shown(op), " ", signature.name, " \"", signature.letters, "\""));
   }

   if (bank.is_indexed)
   {
      lines.emplace_back(kIndexed);
   }

   for (const AnimSymbol& symbol : bank.symbols)
   {
      bool has_index = bank.is_indexed && symbol.index != AnimBank::kUnbound;
      lines.push_back(message(".symbol ", AnimBank::kind_name(symbol.kind), " ", symbol.name,
                              has_index ? message(" ", symbol.index) : ""));
   }

   for (const AnimScript& script : bank.scripts)
   {
      lines.push_back(message(".entry \"", script.name, "\" ", place(script.address)));
   }

   for (const AnimCommand& command : commands)
   {
      if (auto label = labels.find(command.address); label != labels.end())
      {
         lines.push_back(label->second + ":");
      }

      std::string line = message("   ", command.signature.name);

      for (size_t i = 0; i < command.operands.size(); i++)
      {
         char letter = command.signature.letters[i];
         const AnimOperand& operand = command.operands[i];
         line += message(" ", letter == AnimBank::kAddress ? place(operand.value)
                                                           : operand_text(bank, letter, operand));
      }

      lines.push_back(std::move(line));
   }

   return join(lines, "\n") + "\n";
}

std::string operand_text(const AnimBank& bank, char letter, const AnimOperand& operand)
{
   if (operand.list)
   {
      std::vector<std::string> values;
      std::ranges::transform(*operand.list, std::back_inserter(values), [](int value) { return to_text(value); });
      return message("[", join(values, ", "), "]");
   }

   bool is_symbol = AnimBank::kind_of(letter) >= 0 && operand.value < static_cast<int64_t>(bank.symbols.size());
   return is_symbol ? message(std::string(1, letter), ":", bank.symbols[static_cast<size_t>(operand.value)].name)
                    : to_text(operand.value);
}

std::string address_digits(int64_t address)
{
   constexpr size_t kDigits = 4;
   constexpr size_t kPrefix = 2;
   std::string digits = lowered(hex_text(static_cast<uint32_t>(address))).substr(kPrefix);
   return digits.substr(std::min(digits.find_first_not_of('0'), digits.size() - kDigits));
}

} // namespace jasper::anim_assembler
