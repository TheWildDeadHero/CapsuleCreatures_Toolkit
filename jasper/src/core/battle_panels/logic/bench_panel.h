/// @file
/// The Bench panel: test battles of a game, run in a program built from the engine and the game's data.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battles/bench/bench_run.h"

namespace jasper::battle_edits::views
{

class BenchFormPart;
class BenchRunPart;

class BenchPanel : public BattlePanel
{
public:
   explicit BenchPanel(BattlePage& page);
   ~BenchPanel() override;

   /// The chosen scenario, or null.
   Document* scenario() const;

   /// Changes the chosen scenario.
   /// @return whether it went through
   bool change(const std::string& label, const std::function<void(json::Object& scenario)>& change);

   /// Chooses a scenario by its file.
   bool pick(const std::string& path) override;

   /// Shows what a run of the scenario did.
   void show_run(const BenchRun& made);

   void saved() override;
   void reset() override;

protected:
   Document& document(const BattleProject& battle) const override;
   Node build(BattleProject& battle) override;

private:
   /// The chosen scenario, opened, or null; what keeps it from opening goes into a text.
   std::shared_ptr<Document> open(std::string* problem) const;

   static std::vector<std::filesystem::path> files(const BattleProject& battle);
   Node list_node(const BattleProject& battle, const Document* now);
   void save();
   void migrate();

   std::unique_ptr<BenchFormPart> form_;
   std::unique_ptr<BenchRunPart> run_;
   std::filesystem::path picked_;
};

} // namespace jasper::battle_edits::views
