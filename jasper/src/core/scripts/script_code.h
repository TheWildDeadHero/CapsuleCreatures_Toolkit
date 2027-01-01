/// @file
/// The byte code of one script while it is written.
#pragma once

#include <cstddef>
#include <cstdint>
#include <functional>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"
#include "scripts/script_machine.h"

namespace jasper
{

class ScriptCode
{
public:
   /// A jump whose target is not known yet.
   struct Jump
   {
      size_t at;
      std::string label;
      std::optional<json::Object> node;   ///< The statement it comes from, for messages.
      bool is_goto;                       ///< Whether it comes from a "goto", which may also name a script.
   };

   /// @param machine  must outlive this
   /// @param note     hears the name of every command written
   ScriptCode(const ScriptMachine& machine, std::function<void(const std::string&)> note);

   const std::vector<uint8_t>& bytes() const;
   const std::vector<Jump>& jumps() const;
   const std::map<std::string, size_t>& labels() const;

   /// A label no source can name.
   std::string new_label();

   /// Puts a label here.
   void place(const std::string& label);

   /// @name Writing
   ///@{
   void operation(const std::string& name);
   void byte(int64_t value);
   void word(int64_t value);
   void long_word(int64_t value);
   void raw(const std::vector<uint8_t>& values);

   /// A jump's target, filled in later.
   void target(const std::string& label);
   void target(const std::string& label, const json::Object& node, bool is_goto = false);
   ///@}

   /// Puts another command where one stands.
   void replace_operation(size_t index, const std::string& name);

   /// Fills in a jump's target.
   void set_target(const Jump& jump, int64_t value);

private:
   /// A command's number. The compiler only writes commands every engine it supports has.
   int number(const std::string& name) const;
   void write(int64_t value, size_t count);

   const ScriptMachine& machine_;
   std::function<void(const std::string&)> note_;
   std::vector<uint8_t> bytes_;
   std::vector<Jump> jumps_;
   std::map<std::string, size_t> labels_;
   int made_labels_ = 0;
};

} // namespace jasper
