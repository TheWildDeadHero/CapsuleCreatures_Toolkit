/// @file
/// An effect that writes another value to a screen register on every line.
#pragma once

#include <filesystem>
#include <string>
#include <utility>
#include <vector>

#include "compilers/images.h"

namespace jasper
{

/// The engine's limits of such effects.
struct ScanlineLimits
{
   int lines;        ///< Lines of a table: the screen's and one that is read but not shown.
   int blend_max;    ///< Largest weight of a blend.
   int high_shift;   ///< Bits before a value's second half.

   static ScanlineLimits of(const std::filesystem::path& engine);
};

class ScanlineEffect
{
public:
   /// Names with what they stand for.
   using Names = std::vector<std::pair<std::string, std::string>>;

   /// @name The registers
   ///@{
   static constexpr const char* kLayerX = "bg_x";
   static constexpr const char* kLayerY = "bg_y";
   static constexpr const char* kWindow = "win0_h";
   static constexpr const char* kBlend = "blend";
   static const Names& registers();
   ///@}

   /// @name Where a table's values come from
   ///@{
   static constexpr const char* kWave = "wave";
   static constexpr const char* kRamp = "ramp";
   static constexpr const char* kDiamond = "diamond";
   static const Names& sources();
   ///@}

   /// The source a register is used with most.
   static std::string usual_source(const std::string& screen_register);

   explicit ScanlineEffect(const ScanlineLimits& limits);

   /// @name What a new effect starts with
   ///@{
   static constexpr int kNewFrequency = 4;
   static constexpr int kNewAmplitude = 6;
   static constexpr int kNewPeriod = 17;
   static constexpr int kNewRadius = 20;
   ///@}

   std::string screen_register = kLayerX;
   std::string source = kWave;

   int start_line = 0;              ///< The wave's first line.
   int end_line;                    ///< The line after its last.
   int frequency = kNewFrequency;   ///< Waves on 256 lines.
   int amplitude = kNewAmplitude;   ///< The wave's height.
   int delay = 1;                   ///< Frames the wave stands before it moves on.
   int base = 0;                    ///< Added to every value of the wave.
   int period = kNewPeriod;         ///< Lines of a ramp.
   int speed = 1;                   ///< Lines the ramp moves a frame.
   int radius = kNewRadius;         ///< The diamond's first radius.
   int growth = 1;                  ///< What its radius grows a frame.

   /// What is wrong with the settings.
   std::vector<std::string> problems() const;

   /// The values of each line on each frame.
   std::vector<std::vector<int>> tables(int frames) const;

   /// The screen with a table's values: layer A before a chequered layer B.
   PixelImage draw(const std::vector<int>& table) const;

private:
   std::vector<std::vector<int>> wave_tables(int frames) const;
   int ramp(int line) const;
   int diamond(int line, int size) const;

   ScanlineLimits limits_;
};

} // namespace jasper
