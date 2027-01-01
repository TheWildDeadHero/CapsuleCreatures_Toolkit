/// @file
/// See scene_viewer.h.
#include "assets/animation/scene_viewer.h"

#include <algorithm>
#include <cstdlib>
#include <regex>
#include <set>

#include "assets/texts/screen_picture.h"
#include "files.h"
#include "programs/programs.h"
#include "temporary_folder.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr std::chrono::seconds kPatience{60};
constexpr size_t kPixelBytes = 2;
constexpr size_t kPixels = static_cast<size_t>(screen_picture::kWidth) * screen_picture::kHeight;
constexpr size_t kFrameBytes = kPixels * kPixelBytes;

int constant(const std::string& text, const std::string& name, int missing)
{
   std::regex expression(message(R"(\b)", name, R"(\s*=\s*(\d+)\s*;)"));
   std::smatch match;
   return std::regex_search(text, match, expression) ? std::stoi(match.str(1)) : missing;
}

/// Looks for the viewer in a build folder, the one nearest to it first.
std::optional<std::filesystem::path> find_in(const std::filesystem::path& build)
{
   constexpr int kMostDepth = 2;
   std::set<std::pair<int, std::filesystem::path>> found;
   std::error_code problem;

   for (std::filesystem::recursive_directory_iterator entry(build, problem), end; !problem && entry != end;
        entry.increment(problem))
   {
      if (entry.depth() == kMostDepth)
      {
         entry.disable_recursion_pending();
      }

      if (entry->path().filename() == SceneViewer::kProgram && programs::is_program(entry->path()))
      {
         found.emplace(entry.depth(), entry->path());
      }
   }

   return found.empty() ? std::nullopt : std::optional(found.begin()->second);
}

} // namespace

std::vector<AnimScene> SceneViewer::scenes(const std::filesystem::path& engine)
{
   constexpr int kDefaultScenes = 4;
   constexpr int kDefaultFrames = 180;
   static const std::regex kSceneName(R"(\b(\d+) ([a-z]+) \()");
   std::filesystem::path header = engine / "apps/sandbox_anim/src/scenes.h";
   std::string text = is_there(header) ? read_text_file(header) : "";
   int count = constant(text, "kScenes", kDefaultScenes);
   int each = constant(text, "kSceneFrames", kDefaultFrames);
   std::map<int, std::string> names;

   // The header's remark names them: "0 affine (...), 1 scanline (...".
   for (std::sregex_iterator match(text.begin(), text.end(), kSceneName), end; match != end; ++match)
   {
      constexpr size_t kNamePart = 2;
      names[std::stoi(match->str(1))] = match->str(kNamePart);
   }

   std::vector<AnimScene> scenes;

   for (int i = 0; i < count; i++)
   {
      auto name = names.find(i);
      scenes.push_back({i, name != names.end() ? name->second : message("scene ", i), i * each + 1, each});
   }

   return scenes;
}

std::optional<std::filesystem::path> SceneViewer::find(const std::filesystem::path& engine)
{
   if (const char* named = std::getenv(kVariable); named != nullptr && programs::is_program(named))
   {
      return named;
   }

   std::set<std::filesystem::path> builds;
   std::error_code problem;

   for (const auto& entry : std::filesystem::directory_iterator(engine, problem))
   {
      if (entry.path().filename().string().starts_with("build") && entry.is_directory(problem))
      {
         builds.insert(entry.path());
      }
   }

   for (const std::filesystem::path& build : builds)
   {
      if (std::optional<std::filesystem::path> found = find_in(build))
      {
         return found;
      }
   }

   return std::nullopt;
}

SceneViewer::SceneViewer(std::filesystem::path program) : program_(std::move(program))
{
   if (!is_there(program_))
   {
      throw ViewerError(message(program_.filename().string(), ": no such program"));
   }
}

const std::filesystem::path& SceneViewer::program() const
{
   return program_;
}

PixelImage SceneViewer::frame(int number)
{
   constexpr int kReadAhead = 60;
   constexpr int kByteBits = 8;

   if (!has(number))
   {
      std::vector<int> wanted;

      for (int i = 0; i < kReadAhead; i++)
      {
         wanted.push_back(number + i);
      }

      read(wanted);
   }

   const std::vector<uint8_t>& raw = frames_.at(number);
   PixelImage image = PixelImage::blank(screen_picture::kWidth, screen_picture::kHeight);

   for (size_t i = 0; i < kPixels; i++)
   {
      int color = raw[i * kPixelBytes] | raw[i * kPixelBytes + 1] << kByteBits;
      image.set(i, Color5::from_bgr555(color).expanded());
   }

   return image;
}

bool SceneViewer::has(int number) const
{
   return frames_.contains(number);
}

void SceneViewer::read(const std::vector<int>& numbers)
{
   constexpr size_t kMostFrames = 256;
   std::set<int> missing;
   std::ranges::copy_if(numbers, std::inserter(missing, missing.end()), [&](int n) { return n >= 1 && !has(n); });

   while (!missing.empty())
   {
      std::vector<int> wanted;

      while (!missing.empty() && wanted.size() < kMostFrames)
      {
         wanted.push_back(missing.extract(missing.begin()).value());
      }

      std::vector<uint8_t> raw = run_frames(wanted);

      if (raw.size() != kFrameBytes * wanted.size())
      {
         throw ViewerError(message("the viewer wrote ", raw.size(), " bytes for ", wanted.size(), " frames (",
                                   kFrameBytes, " each)"));
      }

      auto from = raw.begin();

      for (int number : wanted)
      {
         frames_[number].assign(from, from + static_cast<std::ptrdiff_t>(kFrameBytes));
         from += static_cast<std::ptrdiff_t>(kFrameBytes);
      }
   }
}

SceneViewer::Check SceneViewer::check() const
{
   Run done = run({"--check"});
   return {done.status == 0, done.text};
}

std::vector<uint8_t> SceneViewer::run_frames(const std::vector<int>& wanted) const
{
   TemporaryFolder folder("capsule_anim_view");
   std::filesystem::path file = folder.path() / "frames.raw";
   std::vector<std::string> numbers;
   std::ranges::transform(wanted, std::back_inserter(numbers), [](int number) { return to_text(number); });
   Run done = run({"--frames", join(numbers, ","), "--out", file.string()});

   if (done.status != 0 || !is_there(file))
   {
      throw ViewerError(message(program_.filename().string(), " failed (", done.status, "): ", done.text));
   }

   return read_file(file);
}

SceneViewer::Run SceneViewer::run(const std::vector<std::string>& arguments) const
{
   ProgramStart start = {{std::filesystem::absolute(program_).string()}};
   start.command.insert(start.command.end(), arguments.begin(), arguments.end());

   try
   {
      ProgramRun ran = programs::run(start, kPatience);
      return {ran.exit_code, trimmed(ran.output + ran.errors)};
   }
   catch (const ProgramTimeout&)
   {
      throw ViewerError(message(program_.filename().string(), ": it did not end within ", int64_t{kPatience.count()},
                                " seconds"));
   }
   catch (const DocumentError& e)
   {
      throw ViewerError(e.what());
   }
}

} // namespace jasper
