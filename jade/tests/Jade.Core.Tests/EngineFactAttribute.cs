using Jade.Core.Engine;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>A test that reads the engine's files; skipped where there is no engine.</summary>
internal sealed class EngineFactAttribute : FactAttribute
{
   public EngineFactAttribute()
   {
      if (EngineFolder.path is null)
      {
         Skip = $"needs the engine: set {EngineFolder.VARIABLE}";
      }
   }
}
