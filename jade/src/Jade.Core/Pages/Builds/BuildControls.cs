using Jade.Core.Panels;

namespace Jade.Core.Pages.Builds;

/// <summary>The build's controls as they are now, for a view that places them itself.</summary>
/// <param name="type">What kind of build.</param>
/// <param name="target">What it is built for.</param>
/// <param name="start">Starts the chosen build.</param>
/// <param name="stop">Stops the build, or the game it started.</param>
public sealed record BuildControls(Choice type, Choice target, Button start, Button stop);
