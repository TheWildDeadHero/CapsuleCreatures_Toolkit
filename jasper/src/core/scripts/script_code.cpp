/// @file
/// See script_code.h.
#include "scripts/script_code.h"

#include <climits>

#include "errors.h"
#include "text.h"

namespace jasper
{

ScriptCode::ScriptCode(const ScriptMachine& machine, std::function<void(const std::string&)> note)
   : machine_(machine), note_(std::move(note))
{
}

const std::vector<uint8_t>& ScriptCode::bytes() const
{
   return bytes_;
}

const std::vector<ScriptCode::Jump>& ScriptCode::jumps() const
{
   return jumps_;
}

const std::map<std::string, size_t>& ScriptCode::labels() const
{
   return labels_;
}

std::string ScriptCode::new_label()
{
   return message(".L", ++made_labels_);
}

void ScriptCode::place(const std::string& label)
{
   labels_[label] = bytes_.size();
}

int ScriptCode::number(const std::string& name) const
{
   try
   {
      return machine_.number(name);
   }
   catch (const ManifestError&)
   {
      return 0;
   }
}

void ScriptCode::operation(const std::string& name)
{
   byte(number(name));
   note_(name);
}

void ScriptCode::replace_operation(size_t index, const std::string& name)
{
   note_(name);
   bytes_[index] = static_cast<uint8_t>(number(name));
}

void ScriptCode::byte(int64_t value)
{
   write(value, sizeof(uint8_t));
}

void ScriptCode::word(int64_t value)
{
   write(value, sizeof(uint16_t));
}

void ScriptCode::long_word(int64_t value)
{
   write(value, sizeof(uint32_t));
}

void ScriptCode::raw(const std::vector<uint8_t>& values)
{
   bytes_.insert(bytes_.end(), values.begin(), values.end());
}

void ScriptCode::write(int64_t value, size_t count)
{
   // The lowest byte first.
   for (size_t i = 0; i < count; i++)
   {
      bytes_.push_back(static_cast<uint8_t>(value >> (i * CHAR_BIT)));
   }
}

void ScriptCode::target(const std::string& label)
{
   jumps_.push_back({bytes_.size(), label, std::nullopt, false});
   word(0);
}

void ScriptCode::target(const std::string& label, const json::Object& node, bool is_goto)
{
   jumps_.push_back({bytes_.size(), label, node, is_goto});
   word(0);
}

void ScriptCode::set_target(const Jump& jump, int64_t value)
{
   bytes_[jump.at] = static_cast<uint8_t>(value);
   bytes_[jump.at + 1] = static_cast<uint8_t>(value >> CHAR_BIT);
}

} // namespace jasper
