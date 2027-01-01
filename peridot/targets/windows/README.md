# Windows

The engine's desktop build, made and run on Windows with MinGW-w64.

## Installing the toolchain
MSYS2 with its UCRT64 GCC and Ninja; `install/install.ps1` installs them. MSYS2's
folders go in front of `PATH` only when no `gcc` is on it. `MSYS2_ROOT` names
another folder than `C:/msys64`.

## Licences
The runtime is linked in, so winpthreads' notice has to go with the program.
