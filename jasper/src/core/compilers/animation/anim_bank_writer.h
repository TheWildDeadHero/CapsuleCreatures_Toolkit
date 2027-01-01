/// @file
/// Builds a bank of animation scripts.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/animation/anim_bank.h"

namespace jasper
{

/// Collects a bank's parts and joins them. Every function throws ManifestError for what a bank can't hold.
class AnimBankWriter
{
public:
   /// Names a symbol, or finds it when it is there already.
   /// @param index  the game's number, or nothing when it is not known
   /// @return its place
   int symbol(int kind, const std::string& name, std::optional<int64_t> index = {});

   /// Declares a command of the game.
   void opcode(int64_t op, const AnimSignature& signature);

   /// Names the place of the next command.
   void label(const std::string& name);

   /// Starts a script here, or at a label.
   void script(const std::string& name, const std::optional<std::string>& label = {});

   /// The opcode and the operands' letters of a command.
   std::pair<int, std::string> signature_of(const std::string& command) const;

   /// @name A command: its opcode, then its operands
   ///@{
   void begin(int op);
   void add_list(const std::vector<int64_t>& values);

   /// Adds the address of a label, which may come later.
   void add_label(const std::string& name);

   /// Adds a number of the size a letter says.
   void add_number(char letter, int64_t value);
   ///@}

   /// The bank.
   /// @param is_indexed  whether every symbol gets a number: the game then needs no names
   std::vector<uint8_t> build(bool is_indexed = false);

private:
   struct Symbol
   {
      int kind;
      std::string name;
      std::optional<int64_t> index;
   };

   struct Script
   {
      std::string name;
      std::string label;
   };

   /// A place in the code that gets a label's address.
   struct LabelUse
   {
      size_t place;
      std::string label;
   };

   /// Gives symbols without a number the free ones, in the order they were named.
   void give_indices();

   std::vector<Symbol> symbols_;
   std::map<std::pair<int, std::string>, int> symbol_places_;
   std::map<int, AnimSignature> opcodes_;
   std::map<std::string, int> opcode_names_;
   std::vector<Script> scripts_;
   std::map<std::string, size_t> labels_;
   std::vector<uint8_t> code_;
   std::vector<LabelUse> addresses_;
};

} // namespace jasper
