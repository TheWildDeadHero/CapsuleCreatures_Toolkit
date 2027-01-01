/// @file
/// See vm_manifest.h.
#include "compilers/extensions/vm_manifest.h"

#include <algorithm>
#include <cctype>

#include "compilers/extensions/vm_steps.h"
#include "compilers/manifests.h"
#include "json/json_text.h"

namespace jasper
{

namespace
{

using manifests::refuse;
using vm_manifest::part;
using vm_manifest::shown;

constexpr const char* kSchema = "capsule.vm-ext/1";
constexpr const char* kArgs = "args";
constexpr const char* kCode = "code";
constexpr const char* kVariable = "variable";
constexpr int64_t kMostOpcode = 0xFF;
constexpr int64_t kMostNative = 0xFFFF;
constexpr int kFirstAnimOpcode = 0x40;

const std::vector<std::string> kMachines = {VmManifest::kScript, VmManifest::kBattle, VmManifest::kAnim,
                                            "effect", "seq", "screen-task"};
const std::vector<std::string> kKinds = {VmOp::kGeneric, VmOp::kAlias, VmOp::kNative};
const std::vector<std::string> kParities = {"pending", kProvenParity};
const std::vector<std::string> kRefKinds = {kCode, kVariable, "table", "value"};

/// The bytes of an operand by its type.
const std::map<std::string, int, std::less<>>& operand_bytes()
{
   constexpr int kHalf = 2;
   constexpr int kWord = 4;
   static const std::map<std::string, int, std::less<>> kBytes = {
      {"u8", 1}, {"s8", 1}, {"u16", kHalf}, {"s16", kHalf}, {"u32", kWord}, {kCode, kWord}, {"ref", kWord},
      {"battler", 1}, {"string", kHalf}, {"template", kHalf}, {"task", kHalf}, {"sound_task", kHalf},
      {"callback", kHalf}, {"data", kHalf}, {kArgs, 0},
   };
   return kBytes;
}

int64_t whole(const json::Value& value, std::string_view what)
{
   if (value.integer() == nullptr)
   {
      refuse(what, ": ", json::repr(value), " is no whole number");
   }

   return *value.integer();
}

int64_t most_id(const VmManifest& manifest)
{
   return manifest.has_script_natives() ? kMostNative : kMostOpcode;
}

json::Array items(const json::Object& from, std::string_view key, const std::string& where)
{
   json::Value found = from.get(key, json::Array());

   if (found.array() != nullptr)
   {
      return *found.array();
   }

   if (!found.is("") && (found.object() == nullptr || !found.object()->empty()))
   {
      refuse(where, ": ", key, " must be a list");
   }

   return {};
}

const json::Object& given_op(const json::Value& entry, const std::string& where)
{
   if (entry.object() == nullptr)
   {
      refuse(where, ": an op is an object");
   }

   return *entry.object();
}

void set_space(VmManifest& made, const json::Object& raw, const std::string& where)
{
   int64_t most = most_id(made);
   json::Object space = part(raw, "space", where);
   made.first = whole(space.get("first", 0), "first");
   made.last = whole(space.get("last", most), "last");

   if (made.first < 0 || made.first > made.last || made.last > most)
   {
      refuse(where, ": opcode space ", made.first, "-", made.last, " out of range");
   }
}

void set_refs(VmManifest& made, const json::Object& raw, const std::string& where)
{
   json::Object refs = part(raw, "refs", where);

   for (const auto& [name, value] : refs)
   {
      if (value.object() != nullptr)
      {
         vm_manifest::check_ref(*value.object());
      }
      else
      {
         whole(value, "refs");
      }

      made.refs.insert(name);
   }
}

void set_operands(VmOp& op, const json::Object& raw, const std::string& where)
{
   op.size = 1;

   for (const json::Value& given : items(raw, "operands", where))
   {
      const json::Object* parts = given.object();
      json::Value name = message("op", op.operands.size() + 1);
      json::Value type = given;

      if (parts != nullptr)
      {
         name = parts->get("name", name);
         type = parts->get("type");
      }

      auto bytes = type.text() != nullptr ? operand_bytes().find(*type.text()) : operand_bytes().end();

      if (bytes == operand_bytes().end())
      {
         refuse(where, ": operand ", json::repr(name), " has an unknown type ", json::repr(type));
      }

      std::string called = json::words(name);

      if (std::ranges::any_of(op.operands, [&](const VmOperand& one) { return one.name == called; }))
      {
         refuse(where, ": two operands are named ", json::repr(name));
      }

      op.operands.push_back({called, bytes->first, op.size});
      op.size = bytes->first == kArgs || !op.size ? std::nullopt : std::optional(*op.size + bytes->second);
   }
}

std::vector<json::Object> steps_of(const json::Object& from, const std::string& label)
{
   std::vector<json::Object> steps;

   for (const json::Value& one : items(from, "expands", label))
   {
      if (one.object() == nullptr)
      {
         refuse(label, ": a step is an object");
      }

      steps.push_back(*one.object());
   }

   return steps;
}

/// Whether a text can name a C++ function.
bool is_symbol(const std::string& text)
{
   auto is_part = [](char c) { return std::isalnum(static_cast<unsigned char>(c)) != 0 || c == '_' || c == ':'; };
   return !text.empty() && std::isdigit(static_cast<unsigned char>(text.front())) == 0 && text.front() != ':' &&
          std::ranges::all_of(text, is_part);
}

void read_native(VmOp& op, const json::Object& raw, bool is_script, const std::string& label)
{
   json::Value symbol = raw.get("symbol", is_script ? json::Value(op.name) : json::Value());
   op.symbol = symbol.text() != nullptr ? *symbol.text() : "";
   op.reason = trimmed(json::words(raw.get("reason", "")));
   op.is_implemented = raw.get("implemented", true).is_truthy();

   if (!is_symbol(op.symbol))
   {
      refuse(label, ": a native needs its C++ symbol");
   }

   if (op.reason.empty())
   {
      refuse(label, ": a native needs a reason (why no generic op or alias works)");
   }

   if (raw.get("candidate").is_null())
   {
      return;
   }

   json::Object candidate = part(raw, "candidate", label);
   json::Value parity = candidate.get("parity", kParities.front());
   op.steps = steps_of(candidate, label);

   if (manifests::place_in(kParities, parity) < 0)
   {
      refuse(label, ": candidate parity must be one of ", join(kParities, ", "));
   }

   op.parity = *parity.text();
}

void read_alias(VmOp& op, const json::Object& raw, const std::string& label)
{
   op.steps = steps_of(raw, label);

   if (op.steps.empty())
   {
      refuse(label, ": an alias needs its steps (expands)");
   }

   if (!op.size)
   {
      refuse(label, ": an alias needs a fixed operand layout (no args list)");
   }
}

VmOp read_op(const json::Object& raw, const json::Object& manifest, const VmManifest& owner, const std::string& where)
{
   int64_t most = most_id(owner);
   int64_t id = raw.integer("id", -1);
   std::string name = raw.text_or("name", "");

   if (name.empty() || id < 0 || id > most)
   {
      refuse(where, ": an op needs a name and an id 0-", most, " (", json::repr(raw), ")");
   }

   std::string label = message(where, ": op ", name, " (", shown(id), ")");

   if (manifests::place_in(kKinds, raw.get("kind")) < 0)
   {
      refuse(label, ": kind must be one of ", join(kKinds, ", "));
   }

   VmOp made;
   made.id = static_cast<int>(id);
   made.name = name;
   made.kind = *raw.text("kind");
   made.raw = raw;
   set_operands(made, raw, label);
   made.waits = raw.get("waits").is_truthy();
   made.overrides = raw.get("override").is_truthy();
   made.owner = json::words(raw.get("owner", manifest.get("owner", "")));
   made.tier = whole(raw.get("tier", manifest.get("tier", 0)), "tier");

   for (const json::Value& hook : items(raw, "glitch", label))
   {
      made.glitch.push_back(json::words(hook));
   }

   if (made.kind == VmOp::kNative)
   {
      read_native(made, raw, owner.has_script_natives(), label);
   }
   else if (made.kind == VmOp::kAlias)
   {
      read_alias(made, raw, label);
   }
   else if (owner.vm != VmManifest::kScript)
   {
      refuse(label, ": only the ", VmManifest::kScript, " VM's manifests declare generic ops");
   }

   return made;
}

void add_inner(VmManifest& made, const json::Object& manifest, const VmOp& op, const json::Object& inner,
               const std::string& where)
{
   const json::Value& selector = inner.get("selector");

   if (std::ranges::none_of(op.operands, [&](const VmOperand& one) { return selector.is(one.name); }))
   {
      refuse(where, ": op ", op.name, ": sub_ops selector ", json::repr(selector), " is not one of its operands");
   }

   std::set<int> seen;

   for (const json::Value& entry : items(inner, "ops", where))
   {
      VmOp child = read_op(given_op(entry, where), manifest, made, message(where, ": ", op.name));

      if (!seen.insert(child.id).second)
      {
         refuse(where, ": ", op.name, ": sub-op id ", child.id, " twice");
      }

      made.sub_ops.push_back(std::move(child));
   }
}

void add(VmManifest& made, const json::Object& manifest, const json::Object& entry, const std::string& where)
{
   VmOp op = read_op(entry, manifest, made, where);
   std::string called = message(where, ": op ", op.name, " (", shown(op.id), ")");
   bool is_generic = made.vm == VmManifest::kAnim && op.id < kFirstAnimOpcode;
   auto has_name = [&](const auto& one) { return one.second.name == op.name; };

   if (made.ops.contains(op.id) || std::ranges::any_of(made.ops, has_name))
   {
      refuse(called, " is a duplicate id or name");
   }

   if (is_generic && !op.overrides)
   {
      refuse(called, " is a generic opcode: mark it override");
   }

   if (!is_generic && (op.id < made.first || op.id > made.last))
   {
      refuse(called, " lies outside the space ", shown(made.first), "-", shown(made.last));
   }

   made.ops.emplace(op.id, op);

   if (!entry.get("sub_ops").is_null())
   {
      add_inner(made, manifest, op, part(entry, "sub_ops", where), where);
   }
}

VmManifest read(const std::filesystem::path& path)
{
   json::Object raw = json::load(path);
   std::string where = path.filename().string();

   if (!raw.get("schema").is(kSchema))
   {
      refuse(where, ": schema must be ", kSchema);
   }

   if (manifests::place_in(kMachines, raw.get("vm")) < 0)
   {
      refuse(where, ": vm must be one of ", join(kMachines, ", "));
   }

   VmManifest made;
   made.path = path;
   made.vm = *raw.text("vm");
   made.table = json::words(raw.get("table", VmManifest::kMainTable));
   made.name = json::words(raw.get("name", path.stem().string()));
   set_space(made, raw, where);
   set_refs(made, raw, where);
   made.dispatch = part(raw, "dispatch", where);

   for (const json::Value& entry : items(raw, "ops", where))
   {
      add(made, raw, given_op(entry, where), where);
   }

   for (const auto& [id, op] : made.ops)
   {
      vm_steps::check(op, made);
   }

   return made;
}

void check_apart(const VmManifest& a, const VmManifest& b)
{
   int64_t first = std::max(a.first, b.first);
   int64_t last = std::min(a.last, b.last);

   if (first <= last)
   {
      refuse(a.file(), " and ", b.file(), " both claim ", a.vm, " opcodes ", shown(first), "-", shown(last));
   }

   for (const auto& [id, op] : a.ops)
   {
      if (b.ops.contains(id))
      {
         refuse(a.file(), " and ", b.file(), " both declare ", a.vm, " opcode ", shown(id));
      }
   }
}

} // namespace

std::string VmManifest::file() const
{
   return path.filename().string();
}

std::string VmManifest::key() const
{
   return vm_manifest::key_of(vm, table);
}

bool VmManifest::has_script_natives() const
{
   return vm == kScript && table == kNativeTable;
}

namespace vm_manifest
{

std::string key_of(const std::string& vm, const std::string& table)
{
   return table == VmManifest::kMainTable ? vm : message(vm, ":", table);
}

std::vector<VmManifest> read_all(const std::vector<std::string>& paths)
{
   std::vector<VmManifest> all;

   for (const std::string& path : paths)
   {
      all.push_back(read(path));
   }

   for (size_t i = 0; i < all.size(); i++)
   {
      for (size_t k = i + 1; k < all.size(); k++)
      {
         if (all[i].key() == all[k].key())
         {
            check_apart(all[i], all[k]);
         }
      }
   }

   return all;
}

std::string shown(int64_t id)
{
   constexpr int kDigits = 2;
   constexpr int64_t kShort = 0x100;
   constexpr int64_t kMiddle = 0x1000;
   std::string text = hex_text(static_cast<uint32_t>(id));
   size_t wanted = id < kShort ? kDigits : id < kMiddle ? kDigits + 1 : kDigits + kDigits;
   return "0x" + lowered(std::string_view(text).substr(text.size() - wanted));
}

void check_ref(const json::Object& given)
{
   constexpr int64_t kPayloads = int64_t{1} << 28;
   constexpr int64_t kMostId = 0xFFF;
   constexpr int64_t kMostOffset = 0xFFFF;
   json::Value kind = given.get("kind", kVariable);
   int64_t id = whole(given.get("id", 0), "id");
   int64_t offset = whole(given.get("offset", 0), "offset");
   int64_t at = kind.integer() != nullptr ? *kind.integer() : manifests::place_in(kRefKinds, kind);

   if (at < 0 && kind.integer() == nullptr)
   {
      refuse(json::repr(kind));
   }

   bool is_payload = at == 0 || at == static_cast<int64_t>(kRefKinds.size()) - 1;

   if (is_payload && (id < 0 || id >= kPayloads))
   {
      refuse("reference payload ", id, " out of range");
   }

   if (!is_payload && (id < 0 || id > kMostId || offset < 0 || offset > kMostOffset))
   {
      refuse("reference id ", id, " or offset ", offset, " out of range");
   }
}

json::Object part(const json::Object& from, std::string_view key, const std::string& where)
{
   json::Value found = from.get(key, json::Object());

   if (found.object() == nullptr)
   {
      refuse(where, ": ", key, " must be an object");
   }

   return *found.object();
}

std::vector<std::string> texts(const json::Object& from, std::string_view key, const std::string& where)
{
   json::Array found = items(from, key, where);

   if (found.texts().size() != found.size())
   {
      refuse(where, ": ", key, " must be texts");
   }

   return found.texts();
}

} // namespace vm_manifest

} // namespace jasper
