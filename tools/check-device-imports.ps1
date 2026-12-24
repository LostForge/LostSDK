# Check the generated ELFs after cargo orbis verify. No live target required.
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot '../target/orbis'
$expected = @{
    controller = 'sceUserServiceInitialize', 'sceUserServiceGetInitialUser', 'scePadInit',
                 'scePadOpen', 'scePadReadState', 'scePadClose'
    display = 'sceKernelGetDirectMemorySize', 'sceKernelAllocateDirectMemory',
              'sceKernelMapDirectMemory', 'sceKernelMunmap', 'sceKernelReleaseDirectMemory',
              'sceVideoOutOpen', 'sceVideoOutClose', 'sceVideoOutSetBufferAttribute',
              'sceVideoOutRegisterBuffers', 'sceVideoOutUnregisterBuffers', 'sceVideoOutSetFlipRate',
              'sceVideoOutGetFlipStatus', 'sceVideoOutSubmitFlip'
    sound = 'sceSysmoduleLoadModuleInternal', 'dlopen', 'dlsym'
}
foreach ($bin in 'playground', 'diagnostics') {
    $expected[$bin] = $expected.controller + $expected.display + $expected.sound + 'scePadRead'
}
foreach ($bin in $expected.Keys) {
    $elf = Join-Path $root "$bin.elf"
    $symbols = llvm-readelf --wide --dyn-syms $elf | ForEach-Object { ($_ -split '\s+')[-1] }
    if ($LASTEXITCODE -ne 0) { throw "Cannot inspect $elf" }
    foreach ($symbol in $expected[$bin]) {
        if ($symbols -cnotcontains $symbol) { throw "$elf lacks $symbol" }
    }
}
# AudioOut is resolved by name at run time. Its exports cannot be checked offline.
foreach ($bin in 'sound', 'playground', 'diagnostics') {
    $names = llvm-strings (Join-Path $root "$bin.elf")
    if ($LASTEXITCODE -ne 0) { throw "Cannot inspect $bin.elf" }
    foreach ($name in 'libSceAudioOut.sprx','sceAudioOutInit','sceAudioOutOpen','sceAudioOutOutput','sceAudioOutClose') {
        if ($names -cnotcontains $name) { throw "$bin.elf lacks $name" }
    }
}
