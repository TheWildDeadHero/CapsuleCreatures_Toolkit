/// @file
/// Makes the function of a point handler.
#pragma once

#include <optional>
#include <set>
#include <string>
#include <vector>

#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/pure_logic.h"

namespace jasper::effects
{

class PureBuilder
{
public:
   /// @param compiler  reports what is wrong
   explicit PureBuilder(Compiler& compiler);

   PureHandler handler(const json::Object& node);

private:
   bool knows(const std::string& name) const;
   std::vector<PureStatement> body(const json::Array* nodes);
   std::optional<PureStatement> statement(const json::Object& node);
   PureStatement let(const json::Object& node);
   std::optional<PureStatement> assign(const json::Object& node);
   PureStatement modify(const json::Object& node);

   PureValue value(const json::Value& node, const std::string& expected = "");
   PureValue reference(const json::Object& node, const std::string& name);
   PureValue call(const json::Object& node, const std::string& name, const std::string& expected);
   PureValue operation(const json::Object& node);
   PureValue refused(std::string_view code, const json::Object& node, std::string_view field, const std::string& what);

   Compiler& compiler_;
   std::vector<std::set<std::string>> blocks_ = {{}};
};

} // namespace jasper::effects
