/// @file
/// The console's four tone channels (two squares, a wave and noise) and its final mix, in whole numbers, as the engine
/// models them for computers (src/hal/common/apu_model).
#pragma once

#include <array>
#include <cstdint>
#include <span>

#include "compilers/audio/audio_rules.h"

namespace jasper::audio
{

/// @name The registers of the tone channels
///@{
namespace tone_registers
{

inline constexpr int kNr10 = 0x00;   ///< Sweep of the first square.
inline constexpr int kNr11 = 0x02;   ///< Its duty and length.
inline constexpr int kNr12 = 0x03;   ///< Its volume and envelope.
inline constexpr int kNr13 = 0x04;   ///< The low bits of its frequency.
inline constexpr int kNr14 = 0x05;   ///< The high ones, and its start.
inline constexpr int kNr21 = 0x08;   ///< Duty and length of the second square.
inline constexpr int kNr22 = 0x09;   ///< Its volume and envelope.
inline constexpr int kNr23 = 0x0C;   ///< The low bits of its frequency.
inline constexpr int kNr24 = 0x0D;   ///< The high ones, and its start.
inline constexpr int kNr30 = 0x10;   ///< The wave's switch and bank.
inline constexpr int kNr31 = 0x12;   ///< Its length.
inline constexpr int kNr32 = 0x13;   ///< Its volume.
inline constexpr int kNr33 = 0x14;   ///< The low bits of its frequency.
inline constexpr int kNr34 = 0x15;   ///< The high ones, and its start.
inline constexpr int kNr41 = 0x18;   ///< Length of the noise.
inline constexpr int kNr42 = 0x19;   ///< Its volume and envelope.
inline constexpr int kNr43 = 0x1C;   ///< Its frequency and period.
inline constexpr int kNr44 = 0x1D;   ///< Its start.
inline constexpr int kNr50 = 0x20;   ///< The volumes of the two sides.
inline constexpr int kNr51 = 0x21;   ///< Which channels go to which side.
inline constexpr int kCount = 0x30;

} // namespace tone_registers
///@}

class ToneModel
{
public:
   /// Bytes of a wave.
   static constexpr int kWaveBytes = rules::kWaveDigits / 2;

   /// The levels of a wave, two to a byte.
   using Wave = std::array<uint8_t, kWaveBytes>;

   /// Starts with the registers as the engine sets them.
   ToneModel();

   /// Chooses stereo, or both sides the same.
   void set_output(bool is_stereo);

   /// A register as it was last written.
   int read(int register_number) const;

   void write(int register_number, int value);

   /// Loads a wave into the bank that does not play.
   void write_wave(const Wave& wave);

   /// Runs one frame.
   /// @param right   the mixed samples of the right side
   /// @param left    those of the left side
   /// @param output  gets the frame, left and right in turn
   void run(std::span<const int8_t> right, std::span<const int8_t> left, std::span<int16_t> output);

   /// Runs one frame of the fine mix, in 16 bits.
   /// @param mixed   the mixed samples, right and left in turn
   /// @param output  gets the frame, left and right in turn
   void run_fine(std::span<const int16_t> mixed, std::span<int16_t> output);

private:
   static constexpr int kChannels = 4;
   static constexpr int kWaveBanks = 2;
   static constexpr int kNoiseStart = 0x7FFF;

   /// One tone channel.
   struct Tone
   {
      bool is_on = false;
      int level = 0;
      int envelope_timer = 0;
      int length = 0;
      int frequency = 0;
      int position = 0;   ///< Its place in the duty or the wave.
      int timer = 0;      ///< Cycles until the next place.
   };

   /// Runs the channels up to a sample of the frame.
   /// @return the frame's cycles so far
   int run_to(int sample, int samples, int done);

   int frequency_of(int channel) const;
   void start(int channel);
   int sweep_time() const;
   bool has_sweep() const;

   /// The frequency after the next step of the sweep.
   int swept() const;

   /// Cycles between two places of a channel.
   int period_of(int channel) const;

   void run_cycles(int cycles);
   void run_noise(int cycles);

   /// One of the 512 steps a second that count lengths, sweeps and envelopes.
   void step_sequencer();
   void step_sweep();
   void step_envelopes();

   /// What the tones add to one side, on the scale of the ten-bit output.
   int tones_of(bool is_left) const;
   int level_of(int channel) const;

   std::array<uint8_t, tone_registers::kCount> registers_ = {};
   std::array<uint8_t, kWaveBytes * kWaveBanks> waves_ = {};
   std::array<Tone, kChannels> tones_ = {};
   bool is_stereo_ = true;
   int noise_ = kNoiseStart;
   int sequencer_cycles_ = 0;
   int sequencer_step_ = 0;
   int sweep_frequency_ = 0;
   int sweep_timer_ = 0;
   bool is_sweeping_ = false;
};

} // namespace jasper::audio
