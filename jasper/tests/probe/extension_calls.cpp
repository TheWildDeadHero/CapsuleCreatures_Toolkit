/// @file
/// Commands of virtual machines (the Python editor's core/vm_ext).
#include "assets/extensions/vm_extensions.h"
#include "calls.h"
#include "compilers/extensions/vm_steps.h"
#include "text.h"

namespace jasper::probe
{

namespace
{

/// A number, or null.
template <typename T>
json::Value or_null(const std::optional<T>& value)
{
   return value ? json::Value(*value) : json::Value();
}

json::Array describe(const VmRow& row)
{
   const VmOp& op = row.op;
   json::Array operands;
   json::Array steps;

   for (const VmOperand& one : op.operands)
   {
      operands.add(message(one.name, ": ", one.type));
   }

   for (const json::Object& step : op.steps)
   {
      steps.add(vm_steps::text_of(step));
   }

   return {row.table, op.id, op.name, op.kind, row.manifest, op.owner, op.tier, op.waits, or_null(op.size), op.symbol,
           op.reason, operands, steps, op.parity, json::Array::of(op.glitch), or_null(row.uses), or_null(row.bytes),
           or_null(row.is_implemented), row.milestone, or_null(row.owner_bytes), join(row.lines(), "\n")};
}

} // namespace

json::Value load_vm_extensions(const json::Object& request)
{
   VmExtensions made({request.texts("manifests"), request.texts("usage"), request.text_or("sizes", "")});
   json::Array rows;
   json::Array summary;
   json::Array filtered;

   for (const VmRow& row : made.rows())
   {
      rows.add(describe(row));
   }

   for (const VmSummary& one : made.summary())
   {
      summary.add(json::Array{one.table, one.ops, one.generic, one.aliases, one.alias_percent(), one.natives,
                              one.proven, or_null(one.unused)});
   }

   for (const auto& [name, kinds] : VmExtensions::filters())
   {
      filtered.add(static_cast<int64_t>(made.filtered("", kinds, request.text_or("text", "")).size()));
   }

   return json::Object{{"errors", json::Array::of(made.errors())}, {"warnings", json::Array::of(made.warnings())},
                       {"report", made.report()}, {"rows", rows}, {"summary", summary}, {"filtered", filtered}};
}

} // namespace jasper::probe
