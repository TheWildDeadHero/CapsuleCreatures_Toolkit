/// @file
/// See effect_ops.h.
#include "compilers/effects/effect_ops.h"

#include <map>

#include "collections.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

/// The instructions: name, values taken from the stack, values put on it, operands.
constexpr std::string_view kTable =
   "End 0 0|Push8 0 1 I8|Push16 0 1 I16|Push32 0 1 I32|Dup 1 2|Drop 1 0|Swap 2 2|Load 0 1 Local|Store 1 0 Local|"
   "Add 2 1|Sub 2 1|Mul 2 1|Div 2 1|Mod 2 1|Neg 1 1|Abs 1 1|Min 2 1|Max 2 1|Clamp 3 1|MulQ8 2 1|Shl 2 1|Shr 2 1|"
   "Pick 1 1 Count|Eq 2 1|Ne 2 1|Lt 2 1|Le 2 1|Gt 2 1|Ge 2 1|Not 1 1|Jmp 0 0 Offset|Jz 1 0 Offset|Jnz 1 0 Offset|"
   "Loop 0 0 Local Offset|ForEach 0 0 Set Subject Local Offset|Next 0 0 Local Offset|Call 0 0 Program|Ret 0 0|"
   "Yield 0 0|Stop 0 0|Fail 0 0|Get 0 1 Ref Subject Argument|Has 0 1 Kind Subject Id|Subj 0 1 Subject|"
   "RoleGet 0 1 Subject Role Element|Set 1 0 Ref Subject Argument|RoleSet 1 0 Subject Role Element|Rand 1 1|"
   "Between 2 1|Chance 2 1|Damage 0 1|DamageHp 1 1 Subject Flags|SelfHit 1 0 Subject|Heal 1 0 Subject|"
   "Inflict 0 1 Subject Id Flags|Cure 0 0 Subject Flags|Stage 1 1 Subject Id|VolOn 1 0 Subject Id|"
   "VolOff 0 0 Subject Id|SideOn 1 0 Subject Id Flags|SideOff 0 0 Subject Id|FieldOn 1 0 Id|FieldOff 0 0 Id|"
   "Weather 1 0 Id|Switch 1 0 Subject Mode|Lock 0 0 Subject Flags|Unlock 0 0 Subject|UseMove 1 0 Subject|"
   "SetTarget 1 0|Credit 1 0|ConsumeItem 0 0 Subject|SetItem 1 0 Subject|SetPassive 1 0 Subject|"
   "SetTypes 0 0 Subject Count|Modify 1 0 Mode|Immune 1 0|Block 0 0 Text|Text 0 0 Text|Say 0 0 Id|Announce 0 0|"
   "Cue 0 0 Id|Ask 0 1 Kind Subject|SayAt 1 0 Id Subject Subject|Restore 1 1 Subject Id Flags|"
   "Raise 1 1 Subject Id Flags|Odds 4 1|ResetStages 0 1 Subject|Delay 2 1 Subject|Reward 1 0|EndBattle 0 0|"
   "Teach 1 1 Subject|CallMove 1 0 Subject Id|DelayHit 1 1 Subject Id|Absorb 0 0|Recruit 1 1 Subject|"
   "Form 0 1 Subject Id|Transform 0 1 Subject|Train 1 1 Subject Id|Encounter 3 0 Mode Id|FieldEffect 1 1 Id|"
   "Inherit 2 1 Subject Role Mode|RecruitRate 2 1 Subject|TransformsWith 1 1 Subject|KeepItem 0 0";

/// The operands' names in the table, in the order of OperandKind.
constexpr std::string_view kOperandNames =
   "I8 I16 I32 Local Offset Set Subject Program Ref Argument Kind Id Role Element Count Flags Text Mode";

constexpr int kBits = 8;

std::vector<Op> read_table()
{
   enum Column : size_t
   {
      kName,
      kPops,
      kPushes,
      kOperands,
   };

   std::vector<std::string> names = split(kOperandNames, ' ');
   std::vector<Op> found;

   for (const std::string& entry : split(kTable, '|'))
   {
      std::vector<std::string> words = split(entry, ' ');
      Op op = {.name = words[kName],
               .operands = {},
               .pops = std::stoi(words[kPops]),
               .pushes = std::stoi(words[kPushes])};

      for (size_t i = kOperands; i < words.size(); i++)
      {
         op.operands.push_back(static_cast<OperandKind>(index_of(names, words[i])));
      }

      found.push_back(std::move(op));
   }

   return found;
}

int read_value(const Code& code, int at, OperandKind kind)
{
   uint32_t value = 0;

   for (int i = size_of(kind) - 1; i >= 0; i--)
   {
      value = (value << kBits) | code.at(static_cast<size_t>(at + i));
   }

   return kind == OperandKind::I8 ? static_cast<int8_t>(value)
      : kind == OperandKind::I16  ? static_cast<int16_t>(value)
                                  : static_cast<int>(value);
}

} // namespace

const std::vector<Op>& ops()
{
   static const std::vector<Op> all = read_table();
   return all;
}

int op_number(std::string_view name)
{
   static const std::map<std::string, int, std::less<>> numbers = []
   {
      std::map<std::string, int, std::less<>> made;

      for (const Op& op : ops())
      {
         made.emplace(op.name, count_of(made));
      }

      return made;
   }();
   return numbers.find(name)->second;
}

bool is_last(const Op& op)
{
   static const std::vector<std::string> names = {"End", "Ret", "Stop", "Fail", "Immune", "Block"};
   return contains(names, op.name);
}

int size_of(OperandKind kind)
{
   switch (kind)
   {
   case OperandKind::I32:
      return sizeof(int32_t);

   case OperandKind::I16:
   case OperandKind::Offset:
   case OperandKind::Program:
   case OperandKind::Text:
      return sizeof(int16_t);

   default:
      return 1;
   }
}

std::vector<Instruction> instructions_of(const Code& code)
{
   std::vector<Instruction> found;

   for (int place = 0; place < count_of(code);)
   {
      int start = place;
      const Op& op = at(ops(), at(code, place++));
      std::vector<int> values;

      for (OperandKind kind : op.operands)
      {
         values.push_back(read_value(code, place, kind));
         place += size_of(kind);
      }

      found.push_back({.at = start, .op = &op, .values = std::move(values)});
   }

   return found;
}

} // namespace jasper::effects
