using Xunit;

namespace Jade.Core.Tests;

/// <summary>Tests that change what the whole program uses, such as the engine's folder: they run alone.</summary>
[CollectionDefinition(NAME, DisableParallelization = true)]
public sealed class SharedSettings
{
   public const string NAME = "shared settings";
}
