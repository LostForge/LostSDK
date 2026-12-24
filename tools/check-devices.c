// Only public header declarations are used. Link exclusively to the selected SDK.
#include <stddef.h>
#include <orbis/Pad.h>
#include <orbis/UserService.h>
#define CHECK(expr) _Static_assert((expr), #expr)
#define SIG(fn, ret, ...) CHECK(__builtin_types_compatible_p(__typeof__(&(fn)), ret (*)(__VA_ARGS__)))
CHECK(sizeof(OrbisPadData) == 120 && _Alignof(OrbisPadData) == 8);
CHECK(offsetof(OrbisPadData, buttons) == 0 && offsetof(OrbisPadData, leftStick) == 4);
CHECK(offsetof(OrbisPadData, rightStick) == 6 && offsetof(OrbisPadData, analogButtons) == 8);
CHECK(offsetof(OrbisPadData, connected) == 76 && offsetof(OrbisPadData, timestamp) == 80);
CHECK(ORBIS_PAD_PORT_TYPE_STANDARD == 0 && ORBIS_USER_SERVICE_ERROR_ALREADY_INITIALIZED == 0x80960003);
SIG(sceUserServiceInitialize, int32_t, void *);
SIG(sceUserServiceGetInitialUser, int32_t, int32_t *);
SIG(scePadInit, int32_t, void);
SIG(scePadOpen, int32_t, int32_t, int32_t, int32_t, void *);
SIG(scePadReadState, int32_t, int32_t, OrbisPadData *);
SIG(scePadRead, int32_t, int32_t, OrbisPadData *, int32_t);
SIG(scePadClose, int32_t, int32_t);

#include <dlfcn.h>
#include <orbis/AudioOut.h>
CHECK(RTLD_NOW == 2 && RTLD_LOCAL == 0 && ORBIS_USER_SERVICE_USER_ID_SYSTEM == 0xff);
CHECK(ORBIS_AUDIO_OUT_PORT_TYPE_MAIN == 0 && ORBIS_AUDIO_OUT_PARAM_FORMAT_S16_STEREO == 1);
CHECK(ORBIS_AUDIO_OUT_ERROR_ALREADY_INIT == 0x8026000e);
SIG(dlopen, void *, const char *, int);
SIG(dlsym, void *, void *, const char *);
SIG(sceAudioOutInit, int32_t, void);
SIG(sceAudioOutOpen, int32_t, int32_t, uint32_t, int32_t, uint32_t, uint32_t, uint32_t);
SIG(sceAudioOutOutput, int32_t, int32_t, const void *);
SIG(sceAudioOutClose, int32_t, int32_t);

#include <orbis/VideoOut.h>
#include <orbis/libkernel.h>
CHECK(sizeof(OrbisVideoOutBufferAttribute) == 40 && _Alignof(OrbisVideoOutBufferAttribute) == 8);
CHECK(sizeof(OrbisVideoOutFlipStatus) == 64 && _Alignof(OrbisVideoOutFlipStatus) == 8);
CHECK(offsetof(OrbisVideoOutFlipStatus, flipArg) == 24);
CHECK(offsetof(OrbisVideoOutFlipStatus, currentBuffer) == 56);
CHECK(ORBIS_VIDEO_OUT_PIXEL_FORMAT_A8B8G8R8_SRGB == 0x80002200);
CHECK(ORBIS_VIDEO_OUT_TILING_MODE_LINEAR == 1 && ORBIS_VIDEO_OUT_BUS_MAIN == 0);
CHECK(ORBIS_VIDEO_OUT_ASPECT_RATIO_16_9 == 0 && ORBIS_VIDEO_OUT_FLIP_60HZ == 0);
CHECK(ORBIS_VIDEO_OUT_FLIP_VSYNC == 1 && ORBIS_KERNEL_WC_GARLIC == 3);
CHECK((ORBIS_KERNEL_PROT_CPU_RW | ORBIS_KERNEL_PROT_GPU_RW) == 0x33);
SIG(sceVideoOutOpen, int32_t, int32_t, int32_t, int32_t, const void *);
SIG(sceVideoOutClose, int32_t, int32_t);
SIG(sceVideoOutSetBufferAttribute, void, void *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);
SIG(sceVideoOutRegisterBuffers, int32_t, int32_t, int32_t, void *const *, int32_t, const OrbisVideoOutBufferAttribute *);
SIG(sceVideoOutUnregisterBuffers, int32_t, int32_t, int32_t);
SIG(sceVideoOutSetFlipRate, int32_t, int32_t, int32_t);
SIG(sceVideoOutSubmitFlip, int32_t, int32_t, int32_t, uint32_t, int64_t);
SIG(sceVideoOutGetFlipStatus, int32_t, int32_t, OrbisVideoOutFlipStatus *);
SIG(sceKernelGetDirectMemorySize, size_t, void);
SIG(sceKernelMapFlexibleMemory, int32_t, void **, size_t, int32_t, int32_t);
SIG(sceKernelReleaseFlexibleMemory, int32_t, void *, size_t);
SIG(sceKernelAllocateDirectMemory, int32_t, int64_t, int64_t, size_t, size_t, int32_t, int64_t *);
SIG(sceKernelMapDirectMemory, int32_t, void **, size_t, int32_t, int32_t, int64_t, size_t);
SIG(sceKernelMunmap, int32_t, void *, size_t);
SIG(sceKernelReleaseDirectMemory, int32_t, int64_t, size_t);
