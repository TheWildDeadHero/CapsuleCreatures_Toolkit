/// @file
/// The instructions of the engine's effect machine.
#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace jasper::effects
{

enum class OperandKind
{
   I8,
   I16,
   I32,
   Local,
   Offset,     ///< A place in the code.
   Set,
   Subject,
   Program,
   Ref,
   Argument,
   Kind,
   Id,
   Role,
   Element,
   Count,
   Flags,
   Text,
   Mode,
};

struct Op
{
   std::string name;
   std::vector<OperandKind> operands;
   int pops;      ///< Values taken from the stack.
   int pushes;    ///< Values put on it.
};

/// An instruction read from code.
struct Instruction
{
   int at;
   const Op* op;
   std::vector<int> values;
};

using Code = std::vector<uint8_t>;

/// Every instruction, in the engine's order.
const std::vector<Op>& ops();

/// The number of an instruction that exists.
int op_number(std::string_view name);

/// Whether a run never goes on behind an instruction.
bool is_last(const Op& op);

/// The bytes an operand takes.
int size_of(OperandKind kind);

/// The instructions of a program, one after the other.
std::vector<Instruction> instructions_of(const Code& code);

} // namespace jasper::effects
