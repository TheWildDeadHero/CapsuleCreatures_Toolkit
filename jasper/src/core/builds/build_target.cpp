/// @file
/// See build_target.h.
#include "builds/build_target.h"

#include <algorithm>

namespace jasper::builds
{

namespace
{

#ifdef __HAIKU__
constexpr const char* kThisComputer = "This PC (Haiku)";
#else
constexpr const char* kThisComputer = "This PC (Linux)";
#endif

} // namespace

const std::vector<BuildTarget>& BuildTarget::all()
{
   static const std::vector<BuildTarget> kAll = {
      {"desktop", kThisComputer, "desktop", RunKind::Native, {""}},
      {"gba", "Game Boy Advance", "gba", RunKind::Gba, {".gba"}},
      {"dreamcast", "Dreamcast", "dc", RunKind::Dreamcast, {".cdi", ".elf"}},
   };
   return kAll;
}

const BuildTarget* BuildTarget::find(const std::string& id)
{
   auto found = std::ranges::find(all(), id, &BuildTarget::id);
   return found != all().end() ? &*found : nullptr;
}

std::string BuildTarget::preset_of(bool is_debug) const
{
   return preset + (is_debug ? "-debug" : "-release");
}

} // namespace jasper::builds
