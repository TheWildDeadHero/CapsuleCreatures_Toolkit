/// @file
/// Shows frames of the engine's animation sandbox, which its viewer program draws.
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/images.h"
#include "errors.h"

namespace jasper
{

/// A scene of the engine's animation sandbox.
struct AnimScene
{
   int index;
   std::string name;
   int first;    ///< Its first frame, from 1.
   int frames;
};

/// The viewer failed; the message says how.
class ViewerError : public StudioError
{
public:
   using StudioError::StudioError;
};

class SceneViewer
{
public:
   /// The environment variable that names the program.
   static constexpr const char* kVariable = "CAPSULE_ANIM_VIEW";

   /// The program's name.
   static constexpr const char* kProgram = "capsule_anim_view";

   /// The scenes, as the engine's sandbox names them.
   static std::vector<AnimScene> scenes(const std::filesystem::path& engine);

   /// Looks for the program: the variable's, then the engine's build folders.
   static std::optional<std::filesystem::path> find(const std::filesystem::path& engine);

   /// Uses a program; throws ViewerError when there is none.
   explicit SceneViewer(std::filesystem::path program);

   const std::filesystem::path& program() const;

   /// A frame's picture. A frame that is not read yet starts the program, which gives the next ones too.
   PixelImage frame(int number);

   /// Whether a frame is read already.
   bool has(int number) const;

   /// Reads frames that are not read yet.
   void read(const std::vector<int>& numbers);

   /// What the program's own check of the scenes says.
   struct Check
   {
      bool is_passed;
      std::string report;
   };

   Check check() const;

private:
   struct Run
   {
      int status;
      std::string text;
   };

   Run run(const std::vector<std::string>& arguments) const;
   std::vector<uint8_t> run_frames(const std::vector<int>& wanted) const;

   std::filesystem::path program_;
   std::map<int, std::vector<uint8_t>> frames_;
};

} // namespace jasper
