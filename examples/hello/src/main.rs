#![cfg_attr(orbis, no_std, no_main)]

orbis::entry!(run);

fn run() -> i32 {
    i32::from(orbis::rt::debug(c"Hello from LostSDK!\n").is_err())
}
