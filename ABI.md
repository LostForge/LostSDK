# ABI evidence

Rust 1.100.1 has no built-in Orbis target. Its x86_64-unknown-freebsd backend
and LLVM-MinGW clang 23.1.8 targeting x86_64-scei-ps4 emitted identical data
layouts for empty modules. Both are x86-64 little-endian with 64-bit pointers,
128-bit stack alignment and the SysV C calling convention. This comparison
covers code generation, without establishing FreeBSD OS or std compatibility.

Use only the [v0.11 SDK](https://github.com/ps4-homebrew-dev/sdk/releases/tag/v0.11)
for startup, linker script and libraries. The [CRT](https://github.com/ps4-homebrew-dev/sdk/blob/v0.11/crt/crt1.c)
calls int main(int, char **, char **). The [runtime header](https://github.com/ps4-homebrew-dev/sdk/blob/v0.11/crt/rtld.h)
declares int sceKernelDebugOutText(int, const char *) and uses channel zero.

## Native link

The CLI selects cfg(orbis), btver2, PIC, no red zone for first-party code
and aborting panics. rust-lld follows the [SDK linker](https://github.com/ps4-homebrew-dev/sdk/blob/v0.11/host/bin/orbis-ld).
The hello ELF uses the FreeBSD OSABI, x86-64 ET_DYN, a CRT entry, a
.sce_process_param section, 0x4000 LOAD alignment and the four SDK libraries
libkernel, libSceLibcInternal, libSceSysmodule and libSceNet as .sprx imports.

IPv4 uses the SDK netinet/in.h and sys/socket.h sockaddr_in layout
(16 bytes, alignment 4, length/family/port/address at 0/1/2/4).
socklen_t is u32. Use network byte order for addresses and ports.
The socket API requires an initialized network stack. Host tests use std UDP.

## Header and import checks

tools/check-abi.c asserts the C declarations against v0.11 headers. Open flags
come from fcntl.h. Pass 0600 as a promoted int for creation. ssize_t is signed
64-bit, size_t unsigned 64-bit and useconds_t unsigned 32-bit. errno is read
through __error immediately after failures. Native heap requests use
posix_memalign with alignment at least 8 and release through free.

The smoke ELF imports open, close, read, write, unlink, socket, bind,
getsockname, sendto, recvfrom, usleep, __error, posix_memalign, free, abort
and sceKernelDebugOutText. Linking verifies symbol resolution only.

## v0.1.0-alpha tag · Windows x64 GNU · 2026-12-23

At the original tag, with the default scratch path, independent builds and
a separate source checkout matched byte-for-byte. SHA-256 values follow.

| ELF | Bytes | SHA-256 |
| --- | ---: | --- |
| hello | 72,784 | `604e563b2cd3ae9c2909226a87a8974f54e79a6983dd1ddc947db3a2c347ad8b` |
| smoke | 82,704 | `8db6c091754f39e3435cd95ce029cb157be88da10443f5358533aa92e675beab` |

## Alternatives checked

- [OrbisFox](https://github.com/Wkrotik/OrbisFox) uses a separately prepared Rust runtime for Gecko.
- [OpenOrbis](https://github.com/OpenOrbis/OpenOrbis-PS4-Toolchain), [ps4-kit](https://github.com/iHaiDeeZ/ps4-kit)
  and [OrbisWeb](https://github.com/iHaiDeeZ/OrbisWeb) provide C/C++ precedents with a different runtime.
  Device declarations are checked against public headers only.

## Device bindings after the alpha tag

tools/check-devices.c checks [OpenOrbis at 0a1aaf9](https://github.com/OpenOrbis/OpenOrbis-PS4-Toolchain/tree/0a1aaf9dd4a92695538bdeb09fb056d06dd11725/include/orbis)
against the PS4 Clang target. The link uses the same v0.11 SDK runtime throughout.
Pad and UserService use as-needed imports. The [standard pad sample](https://github.com/OpenOrbis/OpenOrbis-PS4-Toolchain/blob/0a1aaf9dd4a92695538bdeb09fb056d06dd11725/samples/input/input/controller.cpp)
opens index zero for the initial user. OrbisPadData is 120 bytes, alignment 8.
Connection and timestamp are at offsets 76 and 80. The SDK retains initialized
services for the process lifetime and closes the owned controller on drop.

v0.11 lacks an AudioOut stub. The [pacbrew loader](https://github.com/ps4-homebrew-dev/pacbrew/blob/254eb455399402e2d1a4c8888c8c678a4dc8d956/SDL2/0001-ps4-the-PlayStation-4-platform-with-the-ps4-homebrew.patch#L283-L334)
and [audio driver](https://github.com/ps4-homebrew-dev/pacbrew/blob/254eb455399402e2d1a4c8888c8c678a4dc8d956/SDL2/0002-ps4-an-audio-driver-on-libSceAudioOut.patch#L109-L306)
use module 0x80000001 and the [SDK's dlopen and dlsym](https://github.com/ps4-homebrew-dev/sdk/blob/v0.11/libc/dlfcn.c#L179-L225).
AudioOut resolves Init, Open, Output and Close once, checking each pointer. The
system user's main port takes 256 interleaved signed 16-bit stereo frames at
48 kHz. The two buffers stay allocated through drain and close. A failed close
blocks reopening. If drain also failed, the buffers are retained for safety.
The module stays loaded for the process lifetime. Hardware exports are unverified.

The [VideoOut sample](https://github.com/OpenOrbis/OpenOrbis-PS4-Toolchain/blob/0a1aaf9dd4a92695538bdeb09fb056d06dd11725/samples/_common/graphics.cpp#L86-L132)
uses direct memory type 3 and CPU/GPU access 0x33. Each 1920×1080 slot
rounds up to 8 MiB at 2 MiB alignment. The display maps 16 MiB total.
[ps4-kit](https://github.com/iHaiDeeZ/ps4-kit/blob/9c4db0d987978a6f8220df19c1b2b7f4ca25ffb1/gpu/ps4_vk_wsi.cpp#L687-L699)
maps linear RGBA bytes to 0x80002200. Buffer attributes are 40 bytes and
flip status is 64 bytes. The flip argument and displayed index are at 24 and 56.

Following [OrbisFox](https://github.com/Wkrotik/OrbisFox/blob/e257fdf88236e6e99f0f8b32b005aa712b72f96f/src/ps4/videoout.cpp#L41-L109),
the presenter bounds polling to 2000 attempts, sleeping 1 ms between checks.
Only a matching sequence and displayed slot unlock the previous buffer.
Teardown requests unregister, then closes before unmapping. If neither operation
detaches scanout, keep the mapping until process exit. Never release an allocation
after failed unmapping. These behaviors are tested with host callbacks only.

## Integrated application checks

Playground and diagnostics use the same device imports and loader as the
standalone demos. Their ELFs reference all three device paths. The diagnostics
report uses core::fmt::Write on a String. With the pinned prebuilt alloc,
format! in the filename loop pulled in rust_eh_personality and failed to link.
Native panic handling remains abort-only. No unwinding stub is supplied.

## Unsigned ELF and shadPS4 0.21.0

`build` and `verify` inspect the linked ET_DYN intermediate. `elf` and
`shadps4` also compare two conversions to x86-64 ET_SCE_DYNEXEC with the
[v0.11 ELF conversion function](https://github.com/ps4-homebrew-dev/sdk/blob/v0.11/host/bin/orbis-elf2self#L1073).
The converter hash is pinned. Only the plain ELF stage is used.

The SDK CRT failed during initialization under shadPS4. Only the emulator
profile omits crt1 and libc. It uses a SysV entry and the 96-byte
[process block](https://github.com/ps4-homebrew-dev/sdk/blob/v0.11/crt/crt1.c#L69).
Each allocation maps whole 16 KiB flexible pages. Over-alignment fails.
Four AudioOut import names bind directly to the emulator. Console builds
retain the SDK CRT, allocator and dynamic AudioOut lookup.

Checked the pinned emulator's [file ABI](https://github.com/shadps4-emu/shadPS4/blob/v.0.21.0/src/core/libraries/kernel/file_system.cpp)
for fixed u16 open mode and [network ABI](https://github.com/shadps4-emu/shadPS4/blob/v.0.21.0/src/core/libraries/net/net.cpp)
for 32-bit datagram results and sceNetErrnoLoc. The emulator profile logs
to fd 1 and sleeps after DONE because [process exit](https://github.com/shadps4-emu/shadPS4/blob/v.0.21.0/src/core/libraries/kernel/process.cpp#L325)
is unimplemented. The runner closes its own window and checks both statuses.
scePadInit is stubbed. shadPS4 probes optional libc and Fios2 modules
that these apps do not ship. No hardware compatibility inferred.
