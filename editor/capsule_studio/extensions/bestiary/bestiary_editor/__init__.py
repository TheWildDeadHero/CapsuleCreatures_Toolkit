"""!The studio's bestiary editor extension (the engine's bestiary module).

  - extension.py: register(ctx), what the extension adds
  - panel.py:     the Bestiary panel and its tabs (PySide6; imported only by UI hosts)

The editing logic is the studio's core (capsule_studio.core.bestiary) and its
commands are the studio's `capsule-studio bestiary PROJECT ...` group
(capsule_studio/cli/bestiary_cmds.py); this package is the user-facing part.
Modules import each other relatively (the plugin host loads the package
under a private name).
"""
