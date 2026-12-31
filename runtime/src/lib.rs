use std::cell::Cell;
use std::collections::HashSet;
use std::ffi::{c_char, c_void, OsString};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::iter;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr::{copy_nonoverlapping, null, null_mut};
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use iced_x86::{Decoder, DecoderOptions};
use wartales_hideui_config::load_or_create as load_config;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, HINSTANCE, HMODULE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Diagnostics::Debug::{FlushInstructionCache, ReadProcessMemory};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleW, GetProcAddress,
};
use windows_sys::Win32::System::Memory::{
    VirtualAlloc, VirtualProtect, VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_RESERVE,
    PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY,
    PAGE_READWRITE, PAGE_WRITECOPY,
};
use windows_sys::Win32::System::Threading::{
    CreateThread, GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenThread,
    ResumeThread, SuspendThread, THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    TranslateMessage, MSG, WM_HOTKEY,
};

const HOTKEY_ID: i32 = 0x5754;
const FOG_HOTKEY_ID: i32 = 0x5755;
const PREVIEW_HOTKEY_ID: i32 = 0x5756;
const VK_F7: u32 = 0x76;
const VK_F6: u32 = 0x75;
const LARGE_PREVIEW_HOTKEY_ID: i32 = 0x5757;
const TOMB_AMBIENT_HOTKEY_ID: i32 = 0x5758;
const VK_NUMPAD_DIVIDE: u32 = 0x6F;
// 0 = no request, 1 = portrait (F6), 2 = wide (F7).
static LARGE_PREVIEW_PENDING: AtomicUsize = AtomicUsize::new(0);
const VK_F8: u32 = 0x77;
const MOD_NOREPEAT_FLAGS: u32 = 0x4000;
const HOTKEY_DEBOUNCE_MS: isize = 250;
const VK_NUMPAD0: i32 = 0x60;
const VK_NUMPAD1: i32 = 0x61;
const VK_NUMPAD2: i32 = 0x62;
const VK_NUMPAD3: i32 = 0x63;
const VK_NUMPAD4: i32 = 0x64;
const VK_NUMPAD5: i32 = 0x65;
const VK_NUMPAD6: i32 = 0x66;
const VK_NUMPAD7: i32 = 0x67;
const VK_NUMPAD8: i32 = 0x68;
const VK_NUMPAD9: i32 = 0x69;
const VK_PAGE_DOWN: i32 = 0x22;
const VK_PAGE_UP: i32 = 0x21;
const VK_NUMPAD_ADD: i32 = 0x6B;
const VK_NUMPAD_SUBTRACT: i32 = 0x6D;
const VK_F2: i32 = 0x71;
const TYPE_KIND_OBJ: i32 = 11;
const TYPE_KIND_STRUCT: i32 = 21;
const PATCH_JUMP_SIZE: usize = 12;
const SYMBOL_BUFFER_LEN: usize = 512;
const MAIN_CONTEXT_CODE_OFFSET: usize = 0x08;
const MAIN_CONTEXT_MODULE_OFFSET: usize = 0x10;
const HL_MODULE_FUNCTIONS_PTRS_OFFSET: usize = 0x20;
const HL_MODULE_FUNCTIONS_INDEXES_OFFSET: usize = 0x28;

static DLL_INSTANCE: AtomicIsize = AtomicIsize::new(0);
static LOGGER: OnceLock<Mutex<std::fs::File>> = OnceLock::new();
static HASHLINK: OnceLock<HashLinkApi> = OnceLock::new();
static HASHES: OnceLock<Hashes> = OnceLock::new();
static ORIGINAL_GAME_UPDATE: AtomicIsize = AtomicIsize::new(0);
static GAME_UPDATE_TARGET: AtomicIsize = AtomicIsize::new(0);
static OBJECT_SET_VISIBLE: AtomicIsize = AtomicIsize::new(0);
static SCENE_OBJECT_SET_VISIBLE: AtomicIsize = AtomicIsize::new(0);
static LAYER_ELEMENT_SET_VISIBLE: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL_LAYER_ELEMENT_SET_VISIBLE: AtomicIsize = AtomicIsize::new(0);
static ELEMENT_ON_OVER: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL_ELEMENT_ON_OVER: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL_CITY_WORLD_UPDATE: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL_FIEF_CITY_WORLD_UPDATE: AtomicIsize = AtomicIsize::new(0);
static CITY_WORLD_HIDDEN_OBJECT: AtomicUsize = AtomicUsize::new(0);
static FIEF_CITY_WORLD_HIDDEN_OBJECT: AtomicUsize = AtomicUsize::new(0);
static DETOUR_INSTALLED: AtomicBool = AtomicBool::new(false);
static NEW_HASHLINK_RUNTIME: AtomicBool = AtomicBool::new(false);
static VALIDATED_RUNTIME: OnceLock<RuntimeContext> = OnceLock::new();
static PENDING_TOGGLE: AtomicBool = AtomicBool::new(false);
static UI_HIDDEN: AtomicBool = AtomicBool::new(false);
static REQUESTED_HIDDEN: AtomicBool = AtomicBool::new(false);
static DETOUR_SEEN: AtomicBool = AtomicBool::new(false);
static WORKER_THREAD_STARTED: AtomicBool = AtomicBool::new(false);
static LAST_HOTKEY_MS: AtomicIsize = AtomicIsize::new(0);
static PREFS_SNAPSHOT_VALID: AtomicBool = AtomicBool::new(false);
static PREV_NO_UI: AtomicBool = AtomicBool::new(false);
static PREV_NO_HUDS: AtomicBool = AtomicBool::new(false);
static PREV_NO_UNIT_HUDS: AtomicBool = AtomicBool::new(false);
static PREFS_OBJECT_PTR: AtomicIsize = AtomicIsize::new(0);
static PREF_BOOL_TYPE_PTR: AtomicIsize = AtomicIsize::new(0);
static FREECAM_FOLLOW_SNAPSHOT_VALID: AtomicBool = AtomicBool::new(false);
static PREV_FOLLOW_PLAYER: AtomicBool = AtomicBool::new(false);
static HIDDEN_TARGET_CACHE: OnceLock<Mutex<Vec<CachedTarget>>> = OnceLock::new();
static DIALOG_TARGET_CACHE: OnceLock<Mutex<Vec<CachedTarget>>> = OnceLock::new();

thread_local! {
    static DETOUR_DEPTH: Cell<u32> = const { Cell::new(0) };
}

#[repr(C)]
struct HlType {
    kind: i32,
    _padding: i32,
    data: *mut c_void,
    vobj_proto: *mut *mut c_void,
    mark_bits: *mut u32,
}

#[repr(C)]
struct HlObjField {
    name: *const u16,
    t: *mut HlType,
    hashed_name: i32,
}

#[repr(C)]
struct HlTypeObj {
    nfields: i32,
    nproto: i32,
    nbindings: i32,
    name: *const u16,
    super_type: *mut HlType,
    fields: *mut HlObjField,
    proto: *mut c_void,
    bindings: *mut i32,
    global_value: *mut *mut c_void,
    m: *mut c_void,
    rt: *mut c_void,
}

#[repr(C)]
struct HlFunction {
    findex: i32,
    nregs: i32,
    nops: i32,
    r#ref: i32,
    t: *mut HlType,
    regs: *mut *mut HlType,
    ops: *mut c_void,
    debug: *mut i32,
    obj: *mut HlTypeObj,
    field_name: *const u16,
}

#[repr(C)]
struct HlCode {
    version: i32,
    nints: i32,
    nfloats: i32,
    nstrings: i32,
    nbytes: i32,
    ntypes: i32,
    nglobals: i32,
    nnatives: i32,
    nfunctions: i32,
    nconstants: i32,
    entrypoint: i32,
    ndebugfiles: i32,
    hasdebug: u8,
    _pad: [u8; 7],
    ints: *mut i32,
    floats: *mut f64,
    strings: *mut *mut c_char,
    strings_lens: *mut i32,
    bytes: *mut c_char,
    bytes_pos: *mut i32,
    debugfiles: *mut *mut c_char,
    debugfiles_lens: *mut i32,
    ustrings: *mut *mut u16,
    types: *mut HlType,
    globals: *mut *mut HlType,
    natives: *mut c_void,
    functions: *mut HlFunction,
    constants: *mut c_void,
    alloc: *mut c_void,
    falloc: *mut c_void,
}

// HashLink 2.0 HLB7 layout. Old HLB3-5 builds retain their original
// layout. Validate the complete Fardensa header before using this ABI.
#[repr(C)]
struct HlCodeV7 {
    version: i32,
    file_size: i32,
    build_id: [u8; 16],
    raw_data: *mut u8,
    raw_size: i32,
    nints: i32,
    nfloats: i32,
    nstrings: i32,
    nbytes: i32,
    bytes_size: i32,
    ntypes: i32,
    nglobals: i32,
    nnatives: i32,
    nfunctions: i32,
    nconstants: i32,
    entrypoint: i32,
    ndebugfiles: i32,
    hasdebug: u8,
    ints: *mut i32,
    floats: *mut f64,
    strings: *mut *mut c_char,
    strings_lens: *mut i32,
    bytes: *mut c_char,
    bytes_pos: *mut i32,
    debugfiles: *mut *mut c_char,
    debugfiles_lens: *mut i32,
    ustrings: *mut *mut u16,
    types: *mut *mut HlType,
    types_vslots: *mut i32,
    globals: *mut *mut HlType,
    natives: *mut c_void,
    functions: *mut HlFunctionV7,
}
#[repr(C)]
struct HlFunctionV7 {
    findex: i32,
    nregs: i32,
    nops: i32,
    r#ref: i32,
    nassigns: i32,
    t: *mut HlType,
    regs: *mut *mut HlType,
    ops: *mut c_void,
    debug: *mut i32,
    assigns: *mut i32,
    obj: *mut HlTypeObj,
    field_name: *const u16,
}
// Verified HLB7 profiles, extracted from the original game bytecode.
// Keep version-specific identities together so future updates only need
// a new checked profile, not changes to camera or rendering behavior.
struct Hlb7Build {
    // The on-disk HLB7 length and the length reported by the running
    // HashLink loader can differ. Accept only individually observed
    // lengths for the same exact build ID and metadata counts.
    file_sizes: &'static [i32],
    build_id: [u8;16],
    counts: [i32;10],
    game_update: usize,
    minimap_init: usize,
    preview_resize: usize,
}
static HLB7_BUILDS: [Hlb7Build;3] = [
    Hlb7Build {
        file_sizes: &[21732517],
        build_id: [0x07,0x6b,0xd2,0x5b,0x10,0x02,0x35,0x0b,0x66,0x00,0xb1,0xbd,0x1a,0x59,0xbb,0x66],
        counts: [1763,458,91705,0,54145,39735,613,62551,32632,61601],
        game_update: 4466, minimap_init: 17590, preview_resize: 29268,
    },
    Hlb7Build {
        file_sizes: &[21735083, 21733902],
        build_id: [0x3b,0x67,0x3c,0x69,0x3a,0x5d,0xc0,0xaf,0x17,0x92,0x03,0xaf,0x34,0x72,0xff,0x50],
        counts: [1763,458,91707,0,54145,39736,613,62553,32633,61603],
        game_update: 4466, minimap_init: 17592, preview_resize: 29270,
    },
    // December 22 game update: disk and live HLB7 header agree.
    Hlb7Build {
        // Vanilla, DevMenu v0.18 and combined hidden-inventory variants.
        file_sizes: &[21735557, 21736738, 21736798, 21736883],
        build_id: [0xfd,0xd1,0x08,0x08,0x9e,0x17,0x46,0x05,0x07,0xfa,0xa7,0x8f,0xe9,0x38,0x94,0x31],
        counts: [1763,458,91712,0,54151,39736,613,62558,32633,61608],
        game_update: 4469, minimap_init: 17596, preview_resize: 29275,
    },
];
fn hlb7_profile(nfunctions: usize) -> Option<&'static Hlb7Build> {
    HLB7_BUILDS.iter().find(|b| b.counts[7] as usize == nfunctions)
}
#[derive(Clone, Copy)]
struct CodeMetadata {
    version: i32,
    ntypes: usize,
    nglobals: usize,
    nnatives: usize,
    nfunctions: usize,
    types: usize,
    globals: usize,
    functions: usize,
}
impl CodeMetadata {
    fn read(regions: &[MemoryRegion], addr: usize) -> Option<Self> {
        let version = read_i32_if_readable(regions, addr)?;
        let result = if version == 7 {
            if !is_range_readable(regions, addr, size_of::<HlCodeV7>()) { return None; }
            let c = unsafe { &*(addr as *const HlCodeV7) };
            // Counts and build ID extracted from the supplied Fardensa hlboot.dat.
            // A different HLB7 layout/build fails closed rather than dereferencing
            // an unverified type table.
            let profile = hlb7_profile(c.nfunctions as usize)?;
            if !profile.file_sizes.contains(&c.file_size) || c.build_id != profile.build_id
                || [c.nints,c.nfloats,c.nstrings,c.nbytes,c.ntypes,c.nglobals,c.nnatives,c.nfunctions,c.nconstants,c.entrypoint]
                    != profile.counts {
                return None;
            }
            Self { version, ntypes: c.ntypes as usize, nglobals: c.nglobals as usize,
                nnatives: c.nnatives as usize, nfunctions: c.nfunctions as usize,
                types: c.types as usize, globals: c.globals as usize, functions: c.functions as usize }
        } else if (3..=5).contains(&version) {
            if !is_range_readable(regions, addr, size_of::<HlCode>()) { return None; }
            let c = unsafe { &*(addr as *const HlCode) };
            Self { version, ntypes: c.ntypes as usize, nglobals: c.nglobals as usize,
                nnatives: c.nnatives as usize, nfunctions: c.nfunctions as usize,
                types: c.types as usize, globals: c.globals as usize, functions: c.functions as usize }
        } else { return None; };
        if !(1..=200000).contains(&result.ntypes) || !(1..=200000).contains(&result.nglobals)
            || !(1..=200000).contains(&result.nfunctions) || result.nnatives > 20000 { return None; }
        let type_stride = if version == 7 { size_of::<usize>() } else { size_of::<HlType>() };
        let fn_stride = if version == 7 { size_of::<HlFunctionV7>() } else { size_of::<HlFunction>() };
        if !is_range_readable(regions, result.types, result.ntypes.checked_mul(type_stride)?)
            || !is_range_readable(regions, result.globals, result.nglobals.checked_mul(size_of::<usize>())?)
            || !is_range_readable(regions, result.functions, result.nfunctions.checked_mul(fn_stride)?) { return None; }
        Some(result)
    }
}
#[repr(C)]
struct VDynamic {
    t: *mut HlType,
}

#[repr(C)]
struct HlSetup {
    file_path: *mut u16,
    sys_args: *mut *mut u16,
    sys_nargs: i32,
    _pad: i32,
    throw_jump: *const c_void,
    resolve_symbol: Option<unsafe extern "C" fn(*mut c_void, *mut u16, *mut i32) -> *mut u16>,
}

type HlHashUtf8 = unsafe extern "C" fn(*const c_char) -> i32;
type HlDynGetI = unsafe extern "C" fn(*mut VDynamic, i32, *mut HlType) -> i32;
type HlDynGetP = unsafe extern "C" fn(*mut VDynamic, i32, *mut HlType) -> *mut c_void;
type HlDynGetD = unsafe extern "C" fn(*mut VDynamic, i32) -> f64;
type HlDynSetI = unsafe extern "C" fn(*mut VDynamic, i32, *mut HlType, i32);
type HlDynSetD = unsafe extern "C" fn(*mut VDynamic, i32, f64);
type GameUpdateFn = unsafe extern "system" fn(*mut VDynamic, f64);
type ObjectSetVisibleFn = unsafe extern "system" fn(*mut VDynamic, i32) -> i32;
type ElementOnOverFn = unsafe extern "system" fn(*mut VDynamic, i32);
#[derive(Clone, Copy)]
struct PrefState {
    no_ui: bool,
    no_huds: bool,
    no_unit_huds: bool,
}

#[derive(Clone, Copy, Debug)]
enum VisualKind {
    H2d,
    H3d,
}

struct HashLinkApi {
    hash_utf8: HlHashUtf8,
    dyn_geti: HlDynGetI,
    dyn_getp: HlDynGetP,
    dyn_getd: HlDynGetD,
    dyn_seti: HlDynSetI,
    dyn_setd: HlDynSetD,
    setup: usize,
}

#[derive(Clone, Copy, Default)]
struct Hashes {
    global_ui: i32,
    world: i32,
    mode: i32,
    prefs: i32,
    follow_player: i32,
    root: i32,
    parent: i32,
    current_window: i32,
    windows: i32,
    length: i32,
    array: i32,
    visible: i32,
    no_ui: i32,
    no_huds: i32,
    no_unit_huds: i32,
    camp_window: i32,
    tavern_window: i32,
    rest: i32,
    lock: i32,
    reserve_container: i32,
    tavern_inventory: i32,
    tavern_cant_produce: i32,
    leave_button: i32,
    content: i32,
    exit: i32,
    focus_entry: i32,
    dragged_entry: i32,
    hud_container: i32,
    assignment_hud: i32,
    tool_status: i32,
    assignment_counter: i32,
    assignment_job: i32,
    assigned_portrait: i32,
    camera_travelling: i32,
    dx: i32,
    dy: i32,
    zoom_travelling_speed: i32,
    pitch_travelling_speed: i32,
    rotation_travelling_speed: i32,
}

#[derive(Clone, Copy)]
struct MemoryRegion {
    base: usize,
    size: usize,
    readable: bool,
    writable: bool,
}

#[derive(Clone, Copy)]
struct UiTarget {
    label: &'static str,
    object: *mut VDynamic,
    kind: VisualKind,
}

#[derive(Clone, Copy)]
struct CachedTarget {
    label: &'static str,
    object: usize,
    kind: VisualKind,
}

struct TargetCollector<'a> {
    api: &'a HashLinkApi,
    hashes: Hashes,
    seen: HashSet<usize>,
    targets: Vec<UiTarget>,
}

#[derive(Clone, Copy)]
struct HookSite {
    start: usize,
}

#[derive(Clone, Copy)]
struct RuntimeContext {
    main_context: usize,
    code: usize,
    module: usize,
}

struct DetourDepthGuard;

impl DetourDepthGuard {
    fn enter() -> (Self, bool) {
        let reentrant = DETOUR_DEPTH.with(|depth| {
            let current = depth.get();
            depth.set(current.saturating_add(1));
            current > 0
        });
        (Self, reentrant)
    }
}

impl Drop for DetourDepthGuard {
    fn drop(&mut self) {
        DETOUR_DEPTH.with(|depth| {
            let current = depth.get();
            depth.set(current.saturating_sub(1));
        });
    }
}

/// # Safety
///
/// The caller must provide the current module `HINSTANCE` for the binary that
/// should own config and log resolution. This function is intended to be called
/// from a DLL entrypoint or equivalent bootstrap path.
pub unsafe fn start_runtime(instance: HINSTANCE) {
    DLL_INSTANCE.store(instance as isize, Ordering::Relaxed);
    if WORKER_THREAD_STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let thread = unsafe { CreateThread(null(), 0, Some(worker_thread), null_mut(), 0, null_mut()) };
    if !thread.is_null() {
        unsafe {
            CloseHandle(thread);
        }
    }
}

unsafe extern "system" fn worker_thread(_: *mut c_void) -> u32 {
    log_line("worker thread started | Combined Test 3: Photo Mode #68 + DevMenu v0.18; Num/ shared by active Photo Mode and native console");
    let hotkey = match resolve_hotkey_config() {
        Ok(hotkey) => hotkey,
        Err(err) => {
            log_line(&format!("failed to load hotkey config: {err}"));
            return 0;
        }
    };

    let hotkey_ok = RegisterHotKey(
        null_mut(),
        HOTKEY_ID,
        MOD_NOREPEAT_FLAGS,
        hotkey.virtual_key,
    );
    if hotkey_ok == 0 {
        log_line(&format!("failed to register hotkey {}", hotkey.key_name));
        return 0;
    }
    log_line(&format!("registered hotkey {}", hotkey.key_name));
    let fog_hotkey_ok = hotkey.virtual_key != VK_F8 && RegisterHotKey(
        null_mut(), FOG_HOTKEY_ID, MOD_NOREPEAT_FLAGS, VK_F8,
    ) != 0;
    log_line(if fog_hotkey_ok { "registered F8 fog-of-war toggle" } else { "could not register F8 fog-of-war toggle" });
    let preview_hotkey_ok = hotkey.virtual_key != VK_F7 && RegisterHotKey(
        null_mut(), PREVIEW_HOTKEY_ID, MOD_NOREPEAT_FLAGS, VK_F7,
    ) != 0;
    log_line(if preview_hotkey_ok { "registered F7 wide character viewer" } else { "could not register F7 wide character viewer" });
    let large_preview_hotkey_ok = hotkey.virtual_key != VK_F6 && RegisterHotKey(
        null_mut(), LARGE_PREVIEW_HOTKEY_ID, MOD_NOREPEAT_FLAGS, VK_F6,
    ) != 0;
    log_line(if large_preview_hotkey_ok { "registered F6 portrait character viewer" } else { "could not register F6 portrait character viewer" });
    // DevMenu uses the native Num/ key to open its console.
    // Leave the key unregistered until Photo Mode is requested.
    let quests_ok=RegisterHotKey(null_mut(),QUEST_KEY,MOD_NOREPEAT_FLAGS|2,0x7A)!=0;
    if !quests_ok {log_line("Could not register Ctrl+F11");}
    let mut tomb_ambient_ok = false;
    log_line("Num/: reserved for native DevMenu console outside Photo Mode");
    match resolve_hashlink() {
        Ok(api) => {
            let _ = hashes(api);
            log_line("primed field hashes");
        }
        Err(err) => log_line(&format!("failed to resolve libhl exports: {err}")),
    }

    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.message == WM_HOTKEY && msg.wParam == QUEST_KEY as usize {
            let mut pid=0;
            if GetWindowThreadProcessId(GetForegroundWindow(),&mut pid)!=0 && pid==GetCurrentProcessId() {
                match resolve_hashlink().and_then(ensure_game_update_detour) {
                    Ok(_) => {
                        DETOUR_INSTALLED.store(true, Ordering::Release);
                        QUEST_MENU.store(true, Ordering::Release);
                    }
                    Err(e) => log_line(&format!("Quest menu unavailable: {e}")),
                }
            }
            continue;
        }
        if msg.message == WM_HOTKEY && msg.wParam == TOMB_AMBIENT_HOTKEY_ID as usize {
            let window = GetForegroundWindow();
            let mut pid = 0u32;
            if window.is_null() || GetWindowThreadProcessId(window, &mut pid) == 0
                || pid != GetCurrentProcessId() { continue; }
            if !tomb_photo_active() {
                log_line("Num/: ignored while Photo Mode is inactive");
                continue;
            }
            match resolve_hashlink().and_then(ensure_tomb_ambient_render_detour) {
                Ok(()) => { let _ = TOMB_AMBIENT_PENDING.fetch_update(Ordering::AcqRel, Ordering::Acquire, |pending| Some((pending + 1) % TOMB_LIGHT_CYCLE)); }
                Err(err) => log_line(&format!("Num/ directional tomb light unavailable: {err}")),
            }
            continue;
        }
        if msg.message == WM_HOTKEY && (msg.wParam == LARGE_PREVIEW_HOTKEY_ID as usize
            || msg.wParam == PREVIEW_HOTKEY_ID as usize) {
            let mode=if msg.wParam == PREVIEW_HOTKEY_ID as usize {2usize}else{1usize};
            // Share the existing Bitmap.draw hook with the map fog filter.
            // Installing it does not activate F8 or change map exploration.
            match resolve_hashlink().and_then(|api| {
                ensure_fog_bitmap_draw(api)?;
                if let Err(err)=ensure_preview_render_hooks(api) {
                    log_line(&format!("F6 optional render hooks: {err}"));
                }
                ensure_game_update_detour(api)
            }) {
                Ok(_) => {
                    DETOUR_INSTALLED.store(true, Ordering::Release);
                    LARGE_PREVIEW_PENDING.store(mode, Ordering::Release);
                    log_line(&format!("F{}: character viewer toggle requested",mode+5));
                }
                Err(err) => log_line(&format!("F6 viewer unavailable: {err}")),
            }
            continue;
        }
        if msg.message == WM_HOTKEY && msg.wParam == FOG_HOTKEY_ID as usize {
            match resolve_hashlink() {
                Ok(api) => toggle_visual_fog(api),
                Err(err) => log_line(&format!("F8 fog toggle failed: {err}")),
            }
            continue;
        }
        if msg.message == WM_HOTKEY && msg.wParam == HOTKEY_ID as usize {
            log_line("hotkey pressed");
            let now_ms = now_millis();
            let last_ms = LAST_HOTKEY_MS.load(Ordering::Relaxed);
            if last_ms != 0 && now_ms.saturating_sub(last_ms) < HOTKEY_DEBOUNCE_MS {
                log_line("hotkey ignored by debounce");
                continue;
            }
            match resolve_hashlink() {
                Ok(api) => match ensure_game_update_detour(api) {
                    Ok(site) => {
                        if !DETOUR_INSTALLED.swap(true, Ordering::Relaxed) {
                            log_line(&format!(
                                "installed Game.update detour at {:p}",
                                site.start as *const u8
                            ));
                        }
                        if let Err(err) = ensure_layer_element_visible_detour(api) {
                            log_line(&format!(
                                "failed to install LayerElement.set_visible detour: {err}"
                            ));
                        }
                        if let Err(err) = ensure_element_on_over_detour(api) {
                            log_line(&format!(
                                "failed to install ent.p.Element.onOver detour: {err}"
                            ));
                        }
                        if let Err(err) = ensure_city_world_update_detour(api) {
                            log_line(&format!("failed to install CityWorld.update detour: {err}"));
                        }
                        if let Err(err) = ensure_fief_city_world_update_detour(api) {
                            log_line(&format!(
                                "failed to install FiefCityWorld.update detour: {err}"
                            ));
                        }
                        if let Err(err) = ensure_title_update_detour(api) {
                            log_line(&format!("title update hook failed: {err}"));
                        }
                        // Hide tomb arrows independently of the Num/ light.
                        // Install the shared render hook on Photo Mode entry.
                        if let Err(err) = ensure_tomb_render_hook(api) {
                            log_line(&format!("tomb visual render hook failed: {err}"));
                        }
                        if let Err(err) = ensure_pitch_input_detour(api) {
                            log_line(&format!("extended pitch hook failed: {err}"));
                        }
                        if let Err(err) = ensure_camera_height_detour(api) {
                            log_line(&format!("camera height hook failed: {err}"));
                        }
                        if let Err(err) = ensure_camp_camera_detour(api) {
                            log_line(&format!("camp camera hook failed: {err}"));
                        }
                        if let Err(err) = ensure_fief_camera_detour(api) {
                            log_line(&format!("fief camera hook failed: {err}"));
                        }
                        if let Err(err) = ensure_tavern_camera_detour(api) {
                            log_line(&format!("tavern camera hook failed: {err}"));
                        }
                        if let Err(err) = ensure_battle_pan_detour(api) {
                            log_line(&format!("battle camera hook failed: {err}"));
                        }
                        if PENDING_TOGGLE.load(Ordering::Acquire) {
                            log_line("hotkey ignored while toggle pending");
                            continue;
                        }
                        LAST_HOTKEY_MS.store(now_ms, Ordering::Relaxed);
                        let requested = !REQUESTED_HIDDEN.load(Ordering::Relaxed);
                        if !requested {
                            restore_tile_branch_patch();
                            VISUAL_FOG_DISABLED.store(false, Ordering::Release);
                        }
                        REQUESTED_HIDDEN.store(requested, Ordering::Relaxed);
                        if requested && !tomb_ambient_ok && hotkey.virtual_key != VK_NUMPAD_DIVIDE {
                            tomb_ambient_ok = RegisterHotKey(
                                null_mut(), TOMB_AMBIENT_HOTKEY_ID, MOD_NOREPEAT_FLAGS, VK_NUMPAD_DIVIDE,
                            ) != 0;
                            log_line(if tomb_ambient_ok { "Num/: registered Photo Mode tomb lighting" } else { "Num/: could not register tomb lighting" });
                        } else if !requested && tomb_ambient_ok {
                            if UnregisterHotKey(null_mut(), TOMB_AMBIENT_HOTKEY_ID) != 0 {
                                tomb_ambient_ok = false;
                                log_line("Num/: released to native DevMenu console");
                            } else {
                                log_line("Num/: failed to release tomb lighting hotkey");
                            }
                        }
                        if !requested { TOMB_AMBIENT_PENDING.store(0, Ordering::Release); }
                        PENDING_TOGGLE.store(true, Ordering::Release);
                        TITLE_TOGGLE_GENERATION.fetch_add(1, Ordering::AcqRel);
                        log_line(&format!("requested hidden={requested}"));
                    }
                    Err(err) => log_line(&format!("failed to install Game.update detour: {err}")),
                },
                Err(err) => log_line(&format!("failed to resolve libhl exports: {err}")),
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    if tomb_ambient_ok { UnregisterHotKey(null_mut(), TOMB_AMBIENT_HOTKEY_ID); }
    if quests_ok { UnregisterHotKey(null_mut(), QUEST_KEY); }
    if large_preview_hotkey_ok { UnregisterHotKey(null_mut(), LARGE_PREVIEW_HOTKEY_ID); }
    if preview_hotkey_ok { UnregisterHotKey(null_mut(), PREVIEW_HOTKEY_ID); }
    if fog_hotkey_ok { UnregisterHotKey(null_mut(), FOG_HOTKEY_ID); }
    UnregisterHotKey(null_mut(), HOTKEY_ID);
    log_line("worker thread stopped");
    0
}

// Tomb photography: a dedicated shadow-casting light in the active tomb.
// Ruins.l3d contains a disabled-in-game editor directional light:
// rotation (20.1, 32.5, -151.8) degrees, power 0.91, white.
// Create a separate native PBR DirLight with those settings and dynamic
// shadows. No changes to Environment, renderer indirect flags or cursor.
const TOMB_DIR_POWER: f64 = 0.91;
const TOMB_SHADOW_SIZE: i32 = 2048;
// Off plus eight 45-degree directions. Queue all presses modulo the cycle
// rather than using a boolean (which would cancel every second press).
const TOMB_LIGHT_CYCLE: usize = 9;
static TOMB_AMBIENT_PENDING: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_TOMB_AMBIENT_RENDER: AtomicIsize = AtomicIsize::new(0);
type TombGameRenderFn = unsafe extern "system" fn(*mut VDynamic, *mut VDynamic);
type TombAllocObj = unsafe extern "C" fn(*mut HlType) -> *mut VDynamic;
type TombDirCtor = unsafe extern "system" fn(*mut VDynamic, *mut VDynamic, *mut VDynamic, *mut c_void);
type TombDirRotate = unsafe extern "system" fn(*mut VDynamic, f64, f64, f64);
type TombAddChild = unsafe extern "system" fn(*mut VDynamic, *mut VDynamic);
type TombRemove = unsafe extern "system" fn(*mut VDynamic);
type TombShadowMode = unsafe extern "system" fn(*mut VDynamic, *mut VDynamic) -> *mut VDynamic;
type TombShadowEnabled = unsafe extern "system" fn(*mut VDynamic, u8) -> u8;
type TombShadowSize = unsafe extern "system" fn(*mut VDynamic, i32) -> i32;

struct TombDirApi {
    alloc: TombAllocObj, ctor: usize, ty: usize, rotate: usize,
    attach: usize, remove: usize, shadow_mode: usize, shadow_enable: usize,
    shadow_size: usize, dynamic: usize,
}
static TOMB_DIR_API: OnceLock<TombDirApi> = OnceLock::new();

// Resolve the native constructor from the typed class's binding for
// hl.Class.__constructor__. On the exact December 22 HLB7 profile only,
// the supplied bytecode also provides its verified function ID. Validate
// the register types and JIT entry before using either path.
fn resolve_tomb_dir_ctor(rt: &RuntimeContext) -> Option<(usize, usize)> {
    let regions = collect_regions();
    let code = CodeMetadata::read(&regions, rt.code)?;
    let table_len = code.nfunctions.checked_add(code.nnatives)?;
    let ptrs = read_usize_if_readable(&regions, rt.module.checked_add(HL_MODULE_FUNCTIONS_PTRS_OFFSET)?)?;
    let indexes = read_usize_if_readable(&regions, rt.module.checked_add(HL_MODULE_FUNCTIONS_INDEXES_OFFSET)?)?;
    if !is_range_readable(&regions, ptrs, table_len.checked_mul(size_of::<usize>())?)
        || !is_range_readable(&regions, indexes, table_len.checked_mul(size_of::<i32>())?) { return None; }
    let from_binding = (|| -> Option<usize> {
        let class = resolve_static_object(rt, "h3d.scene.pbr.$DirLight")?;
        let class_ty = unsafe { (*class).t };
        let obj = unsafe { (*class_ty).data as *mut HlTypeObj };
        if !is_range_readable(&regions, obj as usize, size_of::<HlTypeObj>()) { return None; }
        let obj = unsafe { &*obj };
        let count = usize::try_from(obj.nbindings).ok()?;
        if !(1..=16).contains(&count) || !is_range_readable(&regions, obj.bindings as usize, count * 8) { return None; }
        for i in 0..count {
            let at = obj.bindings as usize + i * 8;
            // field 4 is hl.Class.__constructor__, verified in the base
            // class layout and the supplied HLB7 type metadata.
            if read_i32_if_readable(&regions, at)? == 4 {
                return usize::try_from(read_i32_if_readable(&regions, at + 4)?).ok();
            }
        }
        None
    })();
    let validate = |fi: usize| -> Option<(usize, usize)> {
        if fi >= table_len { return None; }
        let idx = usize::try_from(read_i32_if_readable(&regions, indexes + fi * 4)?).ok()?;
        if idx >= code.nfunctions { return None; }
        let (actual, nregs, fty, regs) = if code.version == 7 {
            let f = unsafe { &*(code.functions as *const HlFunctionV7).add(idx) };
            (f.findex, f.nregs, f.t, f.regs)
        } else {
            let f = unsafe { &*(code.functions as *const HlFunction).add(idx) };
            (f.findex, f.nregs, f.t, f.regs)
        };
        if actual as usize != fi || nregs < 4 || !is_range_readable(&regions, fty as usize, size_of::<HlType>())
            || unsafe { (*fty).kind } != 10 || !is_range_readable(&regions, regs as usize, 4 * size_of::<usize>()) { return None; }
        let arg = |i: usize| -> Option<*mut HlType> {
            let p = read_usize_if_readable(&regions, regs as usize + i * size_of::<usize>())?;
            is_range_readable(&regions, p, size_of::<HlType>()).then_some(p as *mut HlType)
        };
        let ty = arg(0)?;
        if !type_inherits_named(ty, "h3d.scene.pbr.DirLight")
            || !type_inherits_named(arg(1)?, "h3d.VectorImpl")
            || !type_inherits_named(arg(2)?, "h3d.scene.Object")
            || unsafe { (*arg(3)?).kind } != 19 { return None; }
        let entry = read_usize_if_readable(&regions, ptrs + fi * size_of::<usize>())?;
        if entry == 0 || !is_range_readable(&regions, entry, 64) { return None; }
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
        if unsafe { VirtualQuery(entry as *const c_void, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) }
            != size_of::<MEMORY_BASIC_INFORMATION>() || mbi.State != MEM_COMMIT
            || !matches!(mbi.Protect & 0xFF, PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE) { return None; }
        log_line(&format!("Num/: native DirLight constructor verified, function {fi}"));
        Some((entry, ty as usize))
    };
    from_binding.and_then(validate).or_else(|| {
        // CodeMetadata::read verifies the complete build ID and counts;
        // never reuse this function number for another build.
        if code.version == 7 && code.nfunctions == 62558 { validate(38683) } else { None }
    })
}
fn resolve_tomb_dir_api(api: &HashLinkApi, rt: &RuntimeContext) -> Option<TombDirApi> {
    let method = |owner: &str, name: &str| find_method_site_from_metadata(rt, owner, name).map(|site| site.start);
    let (ctor, ty) = resolve_tomb_dir_ctor(rt)?;
    let module = unsafe { GetModuleHandleW(wide_nul("libhl.dll").as_ptr()) };
    if module.is_null() { return None; }
    let alloc: TombAllocObj = unsafe { load_export(module, b"hl_alloc_obj\0").ok()? };
    let modes = resolve_static_object(rt, "h3d.pass.$RenderMode")?;
    let key = hash(api, "Dynamic");
    let mode_ty = lookup_field_type(unsafe { (*modes).t }, key, "Dynamic")?;
    if unsafe { (*mode_ty).kind } != 18 { return None; }
    let dynamic = unsafe { (api.dyn_getp)(modes, key, mode_ty) } as *mut VDynamic;
    if dynamic.is_null() || unsafe { (*dynamic).t } != mode_ty { return None; }
    Some(TombDirApi {
        alloc, ctor, ty, dynamic: dynamic as usize,
        rotate: method("h3d.scene.Object", "setRotation")?,
        attach: method("h3d.scene.Object", "addChild")?,
        remove: method("h3d.scene.Object", "remove")?,
        shadow_mode: method("h3d.pass.DirShadowMap", "set_mode")?,
        shadow_enable: method("h3d.pass.DirShadowMap", "set_enabled")?,
        shadow_size: method("h3d.pass.Shadows", "set_size")?,
    })
}
#[derive(Clone, Copy)]
struct TombAmbientState {
    tomb: usize,
    direction_step: usize, // 0 = off; 1..=8 = azimuth offsets 0..315°
    reported_failure: bool,
}
impl TombAmbientState {
    const EMPTY: Self = Self { tomb: 0, direction_step: 0, reported_failure: false };
}
thread_local! {
    static TOMB_AMBIENT_STATE: Cell<TombAmbientState> = const { Cell::new(TombAmbientState::EMPTY) };
    static TOMB_AMBIENT_RUNNING: Cell<bool> = const { Cell::new(false) };
    // Explicit cleanup on disable/scene changes. Do not call into HashLink
    // from a TLS destructor when the game is already shutting down.
    static TOMB_DIR_LIGHT: Cell<*mut TombLiveLight> = const { Cell::new(null_mut()) };
}
fn ensure_tomb_ambient_render_detour(api: &HashLinkApi) -> Result<(), String> {
    // The render hook can already be installed for arrow hiding, but
    // resolve the optional directional-light APIs only when Num/ is used.
    if TOMB_DIR_API.get().is_none() {
        let rt = find_runtime_context(api)?;
        let native = resolve_tomb_dir_api(api, &rt)
            .ok_or_else(|| "native directional light/shadow APIs unavailable; no lighting changes applied".to_string())?;
        let _ = TOMB_DIR_API.set(native);
        log_line("Num/: directional light/shadow APIs resolved");
    }
    ensure_tomb_render_hook(api)
}
fn ensure_tomb_render_hook(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_TOMB_AMBIENT_RENDER.load(Ordering::Acquire) != 0 { return Ok(()); }
    if preview_gc_root_fns().is_none() {
        return Err("required HashLink GC exports unavailable".to_string());
    }
    let rt = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&rt, "Game", "render")
        .ok_or_else(|| "Game.render not found".to_string())?;
    install_checked_map_detour(site.start, tomb_ambient_render_detour as *const c_void,
        &ORIGINAL_TOMB_AMBIENT_RENDER)?;
    log_line("Photo Mode: installed tomb render hook (arrows and optional directional light)");
    Ok(())
}
fn tomb_obj(api: &HashLinkApi, obj: *mut VDynamic, name: &str) -> Option<*mut VDynamic> {
    dyn_get_object(api, obj, hash(api, name), name)
}
fn tomb_is_type(p: *mut VDynamic, name: &str) -> bool {
    !p.is_null() && type_inherits_named(unsafe { (*p).t }, name)
}
// Match the existing free-camera gate: the Photo Mode request must
// still be active and the actual UI-hide state must have been applied.
fn tomb_photo_active() -> bool {
    REQUESTED_HIDDEN.load(Ordering::Acquire) && hidden_active()
}
fn active_tomb(api: &HashLinkApi, game: *mut VDynamic) -> Option<(*mut VDynamic, *mut VDynamic)> {
    let mode = tomb_obj(api, game, "mode")?;
    if !tomb_is_type(mode, "world.Ruins") && !tomb_is_type(mode, "world.RuinsHallway") { return None; }
    let tomb = tomb_obj(api, mode, "ruins")?;
    tomb_is_type(tomb, "ent.Ruins").then_some((mode, tomb))
}
fn tomb_light_scene(api: &HashLinkApi, mode: *mut VDynamic) -> Option<*mut VDynamic> {
    let scene = tomb_obj(api, mode, "s3d")?;
    if !tomb_is_type(scene, "h3d.scene.Scene") { return None; }
    let renderer = tomb_obj(api, scene, "renderer")?;
    tomb_is_type(renderer, "h3d.scene.pbr.Renderer").then_some(scene)
}
struct TombLightRoot {
    slot: Box<*mut c_void>,
    remove: PreviewGcRootFn,
}
impl TombLightRoot {
    fn new(ptr: *mut VDynamic) -> Option<Self> {
        if ptr.is_null() { return None; }
        let (add, remove) = preview_gc_root_fns()?;
        let mut slot = Box::new(ptr.cast::<c_void>());
        unsafe { add((&mut *slot as *mut *mut c_void).cast()); }
        Some(Self { slot, remove })
    }
    fn ptr(&self) -> *mut VDynamic { (*self.slot).cast() }
}
impl Drop for TombLightRoot {
    fn drop(&mut self) {
        unsafe { (self.remove)((&mut *self.slot as *mut *mut c_void).cast()); }
    }
}
// world.Ruins.init loads exactly four arrow models into its own
// Array<Object>. world.Ruins.update also reads their visibility bit for
// cursor-light intensity. Hide ONLY the currently visible arrow roots
// during Game.render and restore that bit before simulation resumes.
// Reuse the native GC roots so a scene change during render cannot leave
// a stale object address to restore.
static TOMB_ARROWS_LOGGED: AtomicBool = AtomicBool::new(false);
struct TombArrowScope {
    api: &'static HashLinkApi,
    hidden: Vec<TombLightRoot>,
}
impl TombArrowScope {
    fn begin(api: &'static HashLinkApi, mode: *mut VDynamic) -> Option<Self> {
        if !tomb_is_type(mode, "world.Ruins") { return None; }
        let arrows = battle_visual_array(api, mode, "arrows");
        // The current game creates four. If the structure changes in an
        // update, fail closed instead of masking an unexpected array.
        if arrows.is_empty() || arrows.len() > 4 { return None; }
        let mut scope = Self { api, hidden: Vec::with_capacity(arrows.len()) };
        for arrow in arrows {
            if !tomb_is_type(arrow, "h3d.scene.Object") { continue; }
            if preview_int(api, arrow, "flags").is_none_or(|flags| flags & 2 == 0) { continue; }
            let Some(root) = TombLightRoot::new(arrow) else { continue; };
            if set_slot_model_visible(api, arrow, false) {
                scope.hidden.push(root);
            }
        }
        if scope.hidden.is_empty() { return None; }
        if !TOMB_ARROWS_LOGGED.swap(true, Ordering::Relaxed) {
            log_line(&format!("Photo Mode: hid {} tomb exit arrow model(s) for render", scope.hidden.len()));
        }
        Some(scope)
    }
}
impl Drop for TombArrowScope {
    fn drop(&mut self) {
        for root in &self.hidden {
            // Set only the original visible bit; other engine flags may
            // have changed as part of normal rendering.
            set_slot_model_visible(self.api, root.ptr(), true);
        }
    }
}

struct TombLiveLight {
    root: TombLightRoot,
    scene: usize,
    direction_step: usize,
}
fn tomb_detach_light(api: &HashLinkApi) {
    let p = TOMB_DIR_LIGHT.with(|cell| cell.replace(null_mut()));
    if p.is_null() { return; }
    let live = unsafe { Box::from_raw(p) };
    if tomb_obj(api, live.root.ptr(), "parent").is_some() {
        if let Some(native) = TOMB_DIR_API.get() {
            let remove: TombRemove = unsafe { std::mem::transmute(native.remove) };
            // Native onRemove disposes the owned shadow map.
            unsafe { remove(live.root.ptr()); }
        }
    }
    log_line("Num/: removed photo-only directional light");
}
fn tomb_set_int(api: &HashLinkApi, obj: *mut VDynamic, name: &str, value: i32) -> Option<()> {
    let key = hash(api, name);
    let ty = lookup_field_type(unsafe { (*obj).t }, key, name)?;
    if unsafe { (*ty).kind } != 3 { return None; }
    unsafe { (api.dyn_seti)(obj, key, ty, value); }
    Some(())
}
fn tomb_set_float(api: &HashLinkApi, obj: *mut VDynamic, name: &str, value: f64) -> Option<()> {
    preview_number(api, obj, name)?;
    write_number_field(api, obj, hash(api, name), value);
    Some(())
}
// Keep the editor light's pitch/roll and rotate only its Z (vertical)
// azimuth. Native Object.setRotation updates the transform and the
// dynamic shadow map on the next render pass.
fn tomb_rotate_light(light: *mut VDynamic, direction_step: usize) -> Option<()> {
    if !(1..TOMB_LIGHT_CYCLE).contains(&direction_step) { return None; }
    let native = TOMB_DIR_API.get()?;
    let rotate: TombDirRotate = unsafe { std::mem::transmute(native.rotate) };
    let azimuth = -151.8_f64 + 45.0 * (direction_step - 1) as f64;
    unsafe { rotate(light, 20.1_f64.to_radians(), 32.5_f64.to_radians(), azimuth.to_radians()); }
    Some(())
}
fn tomb_create_light(api: &HashLinkApi, scene: *mut VDynamic, direction_step: usize) -> Option<TombLiveLight> {
    let native = TOMB_DIR_API.get()?;
    let ctor: TombDirCtor = unsafe { std::mem::transmute(native.ctor) };
    let attach: TombAddChild = unsafe { std::mem::transmute(native.attach) };
    let mode: TombShadowMode = unsafe { std::mem::transmute(native.shadow_mode) };
    let enable: TombShadowEnabled = unsafe { std::mem::transmute(native.shadow_enable) };
    let size: TombShadowSize = unsafe { std::mem::transmute(native.shadow_size) };
    let root = TombLightRoot::new(unsafe { (native.alloc)(native.ty as *mut HlType) })?;
    let light = root.ptr();
    if !tomb_is_type(light, "h3d.scene.pbr.DirLight") { return None; }
    // Same native constructor used by hrt.prefab.Light.makeObject; null
    // direction/parent/cascade creates an independent DirShadowMap.
    unsafe { ctor(light, null_mut(), null_mut(), null_mut()); }
    let shadows = tomb_obj(api, light, "shadows")?;
    if !tomb_is_type(shadows, "h3d.pass.DirShadowMap") { return None; }
    tomb_set_float(api, light, "power", TOMB_DIR_POWER)?;
    tomb_rotate_light(light, direction_step)?;
    unsafe { size(shadows, TOMB_SHADOW_SIZE); }
    // Native PCF sampling, matching the game's own light prefab path.
    tomb_set_int(api, shadows, "samplingKind", 2)?;
    tomb_set_float(api, shadows, "pcfScale", 1.5)?;
    tomb_set_float(api, shadows, "bias", 0.01)?;
    unsafe {
        mode(shadows, native.dynamic as *mut VDynamic);
        enable(shadows, 1);
    }
    if preview_bool(api, shadows, "enabled") != Some(true)
        || tomb_obj(api, shadows, "mode")? as usize != native.dynamic { return None; }
    unsafe { attach(scene, light); }
    if tomb_obj(api, light, "parent") != Some(scene) {
        let remove: TombRemove = unsafe { std::mem::transmute(native.remove) };
        unsafe { remove(light); }
        return None;
    }
    log_line(&format!("Num/: native directional editor light enabled, power {:.2}, dynamic PCF {} (no ambient override)",
        TOMB_DIR_POWER, TOMB_SHADOW_SIZE));
    Some(TombLiveLight { root, scene: scene as usize, direction_step })
}
fn tomb_ensure_light(api: &HashLinkApi, scene: *mut VDynamic, direction_step: usize) -> bool {
    let p = TOMB_DIR_LIGHT.with(Cell::get);
    if !p.is_null() {
        let live = unsafe { &mut *p };
        if live.scene == scene as usize && tomb_obj(api, live.root.ptr(), "parent") == Some(scene) {
            if live.direction_step != direction_step {
                if tomb_rotate_light(live.root.ptr(), direction_step).is_none() { return false; }
                live.direction_step = direction_step;
            }
            return true;
        }
        tomb_detach_light(api);
    }
    match tomb_create_light(api, scene, direction_step) {
        Some(live) => {
            TOMB_DIR_LIGHT.with(|cell| cell.set(Box::into_raw(Box::new(live))));
            true
        }
        None => false,
    }
}

unsafe extern "system" fn tomb_ambient_render_detour(game: *mut VDynamic, engine: *mut VDynamic) {
    let addr = ORIGINAL_TOMB_AMBIENT_RENDER.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: TombGameRenderFn = std::mem::transmute(addr);
    if TOMB_AMBIENT_RUNNING.with(|running| running.replace(true)) {
        original(game, engine);
        return;
    }
    let presses = TOMB_AMBIENT_PENDING.swap(0, Ordering::AcqRel);
    let mut state = TOMB_AMBIENT_STATE.with(Cell::get);
    let mut arrow_scope = None;
    if let Some(api) = HASHLINK.get() {
        if !tomb_photo_active() {
            // Remove the real light before drawing the first normal-mode
            // frame, discard pending presses and reset the direction.
            tomb_detach_light(api);
            if state.direction_step != 0 { log_line("Num/: normal lighting restored on Photo Mode exit"); }
            if presses != 0 { log_line("Num/: ignored while Photo Mode is inactive"); }
            state = TombAmbientState::EMPTY;
        } else if let Some((mode, tomb)) = active_tomb(api, game) {
            if state.tomb != tomb as usize {
                tomb_detach_light(api);
                state = TombAmbientState { tomb: tomb as usize, ..TombAmbientState::EMPTY };
            }
            if presses != 0 {
                state.direction_step = (state.direction_step + presses) % TOMB_LIGHT_CYCLE;
                state.reported_failure = false;
                if state.direction_step == 0 {
                    log_line("Num/: directional tomb light disabled");
                } else {
                    log_line(&format!("Num/: directional tomb light {}/8 ({} degrees from original)",
                        state.direction_step, (state.direction_step - 1) * 45));
                }
            }
            if state.direction_step != 0 {
                if let Some(scene) = tomb_light_scene(api, mode) {
                    if !state.reported_failure && !tomb_ensure_light(api, scene, state.direction_step) {
                        tomb_detach_light(api);
                        state.reported_failure = true;
                        log_line("Num/: could not create shadow-casting light; original lighting unchanged");
                    }
                } else {
                    tomb_detach_light(api);
                }
            } else {
                tomb_detach_light(api);
            }
            // Hide navigation markers only for the draw, even when the
            // optional directional light is switched off.
            arrow_scope = TombArrowScope::begin(api, mode);
        } else {
            tomb_detach_light(api);
            if state.direction_step != 0 { log_line("Num/: normal lighting restored on tomb exit"); }
            if presses != 0 { log_line("Num/: ignored outside a tomb"); }
            state = TombAmbientState::EMPTY;
        }
    }
    TOMB_AMBIENT_STATE.with(|cell| cell.set(state));
    original(game, engine);
    drop(arrow_scope);
    TOMB_AMBIENT_RUNNING.with(|running| running.set(false));
}

const QUEST_KEY: i32 = 0x5759;
static QUEST_MENU: AtomicBool = AtomicBool::new(false);
const PATHS: [(&str,&str,&str);4] = [
    ("Crime","Ended","The Baron's Tale I - Septelle (Gosenberg-Pass)"),
    ("Knowledge","End","The Scholars' Tale I - Edoran-Pass"),
    ("Trade","End","The Broker's Tale - Stromkapp"),
    ("Might","Done","The Tale of the Brotherhood - Marheim"),
];

fn quest_world(api:&HashLinkApi, game:*mut VDynamic) -> Option<(*mut VDynamic,*mut HlType)> {
    if game.is_null() { return None; }
    let ty=unsafe { (*game).t };
    let boolean=lookup_field_type(ty,hash(api,"isMulti"),"isMulti")?;
    if boolean.is_null() || unsafe { (*boolean).kind }!=7 { return None; }
    for field in ["isMulti","isCoopGame","fading"] {
        if unsafe { (api.dyn_geti)(game,hash(api,field),boolean) }!=0 {return None;}
    }
    let map=tomb_obj(api,game,"world")?;
    if tomb_obj(api,game,"mode")?!=map { return None; }
    let state=tomb_obj(api,game,"state")?;
    if !type_inherits_named(unsafe { (*state).t },"st.GameState") {return None;}
    let dyn_ty=lookup_field_type(unsafe {(*state).t},hash(api,"scriptGlobals"),"scriptGlobals")?;
    if dyn_ty.is_null() || unsafe {(*dyn_ty).kind}!=9 {return None;}
    let globals=tomb_obj(api,state,"scriptGlobals")?;
    // The global script namespace and its "world" field are HashLink HDynObj.
    let dynamic=|v:*mut VDynamic| unsafe { !v.is_null() && !(*v).t.is_null() && (*(*v).t).kind==16 };
    if !dynamic(globals) {return None;}
    let world=unsafe {(api.dyn_getp)(globals,hash(api,"world"),dyn_ty)} as *mut VDynamic;
    if !dynamic(world) || unsafe {(api.dyn_geti)(world,hash(api,"pmMenu4"),boolean)}==0 {return None;}
    Some((world,boolean))
}

fn quest_status(api:&HashLinkApi,w:*mut VDynamic,b:*mut HlType,index:usize)->&'static str {
    let (path,end,_)=PATHS[index];
    let flag=|name:String| unsafe {(api.dyn_geti)(w,hash(api,&name),b)!=0};
    if flag(format!("path{path}1{end}")) { "abgeschlossen" }
    else if flag(format!("path{path}1Started")) || flag(format!("path{path}1Accepted")) { "aktiv" }
    else if flag(format!("pm{path}")) { "vorgemerkt" }
    else { "" }
}

// Run on the update thread so no script object crosses a thread boundary.
fn show_quest_menu(api:&HashLinkApi,game:*mut VDynamic) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let wide=|s:&str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    unsafe {
        let hwnd=GetForegroundWindow();
        let mut pid=0;
        if hwnd.is_null() || GetWindowThreadProcessId(hwnd,&mut pid)==0 || pid!=GetCurrentProcessId(){return;}
        let Some((world,boolean))=quest_world(api,game) else {
            log_line("Quest menu unavailable: check world mode, single player and Test 4 resources");
            MessageBoxW(hwnd,wide("Auf der Weltkarte im Einzelspieler öffnen. Test 4 muss per Installer eingerichtet sein.").as_ptr(),wide("Pfadquests").as_ptr(),MB_OK);
            return;
        };
        let menu=CreatePopupMenu();
        if menu.is_null(){return;}
        AppendMenuW(menu,MF_GRAYED,0,wide("Pfadquests auswählen – danach speichern und neu laden").as_ptr());
        AppendMenuW(menu,MF_SEPARATOR,0,null());
        for (i,&(_,_,title)) in PATHS.iter().enumerate(){
            let status=quest_status(api,world,boolean,i);
            let mut label=format!("&{}   {}",i+1,title);
            if !status.is_empty(){label.push_str(&format!("   [{status}]"));}
            AppendMenuW(menu,if status.is_empty(){MF_STRING}else{MF_GRAYED},i+1,wide(&label).as_ptr());
        }
        AppendMenuW(menu,MF_SEPARATOR,0,null());
        AppendMenuW(menu,MF_STRING,5,wide("Schließen").as_ptr());
        let mut pt=zeroed();
        GetCursorPos(&mut pt);
        let id=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_NONOTIFY,pt.x,pt.y,0,hwnd,null()) as usize;
        DestroyMenu(menu);
        if !(1..=4).contains(&id){return;}
        let Some((w,b))=quest_world(api,game) else {return;};
        if w!=world || !quest_status(api,w,b,id-1).is_empty(){return;}
        let name=format!("pm{}",PATHS[id-1].0);
        (api.dyn_seti)(w,hash(api,&name),b,1);
        let ok=(api.dyn_geti)(w,hash(api,&name),b)!=0;
        log_line(&format!("Quest menu {name} queued={ok}"));
        let result=if ok {"Vorgemerkt. Weitere Reihen mit Strg+F11 auswählen, dann speichern und den Spielstand neu laden."}else{"Auswahl konnte nicht gespeichert werden."};
        MessageBoxW(hwnd,wide(result).as_ptr(),wide(PATHS[id-1].2).as_ptr(),MB_OK);
    }
}

unsafe extern "system" fn game_update_detour(game: *mut VDynamic, dt: f64) {
    if !DETOUR_SEEN.swap(true, Ordering::Relaxed) {
        log_line("Game.update detour entered");
    }
    let original_addr = ORIGINAL_GAME_UPDATE.load(Ordering::Relaxed);
    if original_addr == 0 {
        return;
    }
    let original: GameUpdateFn = std::mem::transmute(original_addr);
    let (_depth_guard, reentrant) = DetourDepthGuard::enter();
    if reentrant {
        original(game, dt);
        return;
    }

    if QUEST_MENU.swap(false,Ordering::AcqRel) { if let Ok(api)=resolve_hashlink(){show_quest_menu(api,game);} }
    // Sample Num5 once before any held-key checks can consume its low bit.
    let _reset_input = CameraResetInputScope::begin();
    restore_place_camera_height(game);
    let preview_was_active=large_preview_visible();
    restore_preview_freecam(game);
    restore_large_preview_layout(game);
    restore_character_preview(game);
    let toggle_requested = PENDING_TOGGLE.swap(false, Ordering::AcqRel);
    let was_hidden = hidden_active();
    let desired_hidden = REQUESTED_HIDDEN.load(Ordering::Relaxed);
    // Restore only the live deployment markers hidden in the previous frame.
    restore_battle_slot_models(game);
    restore_battle_extra_visuals(game);
    if toggle_requested || was_hidden != desired_hidden {
        log_line(&format!(
            "frame state toggle_requested={toggle_requested} desired_hidden={desired_hidden} was_hidden={was_hidden}"
        ));
    }
    if !desired_hidden && was_hidden {
        PLACE_CAMERA_STATE.with(|s| s.set(PlaceCameraState::default()));
        stop_held_camera_travel(game);
        reset_battle_pan(game);
        reset_fief_camera(game);
        reset_camp_camera(game);
        reset_camera_height(game);
        stop_extended_pitch_on_exit(game);
        clear_camera_reset_snapshot();
        log_line("entering restore branch");
        if let Err(err) = restore_freecam_follow_state(game) {
            log_line(&format!("freecam follow restore skipped: {err}"));
        }
        match restore_pref_state(game) {
            Ok(pref_state) => {
                log_line(&format!(
                    "set prefs noUi={} noHuds={} noUnitHuds={}",
                    pref_state.no_ui, pref_state.no_huds, pref_state.no_unit_huds
                ));
            }
            Err(err) => log_line(&format!("toggle skipped: {err}")),
        }
        let preview_input=begin_preview_page_keys(game,preview_was_active);
        original(game, dt);
        let preview_page_masked=preview_input.is_some();
        drop(preview_input);
        update_large_preview(game);
        update_preview_freecam(game, dt, preview_page_masked);
        update_character_preview(game);
        match restore_tavern_hidden_state(game) {
            Ok(changed) if changed > 0 => log_line(&format!("restored {changed} Tavern target(s)")),
            Ok(_) => {}
            Err(err) => log_line(&format!("tavern restore skipped: {err}")),
        }
        match apply_dialog_hidden_state(game, false, true) {
            Ok(true) => log_line("restored dialog window"),
            Ok(false) => {}
            Err(err) => log_line(&format!("dialog restore skipped: {err}")),
        }
        clear_dialog_targets();
        UI_HIDDEN.store(false, Ordering::Relaxed);
        clear_hidden_targets();
        log_line("toggle applied hidden=false prefs-only");
        return;
    }

    // Set velocities before the game's camera update. A released key
    // produces zero travel immediately, not another accumulated movement.
    if desired_hidden && was_hidden {
        prepare_battle_pan(game);
        discard_inactive_fief_camera(game);
        discard_inactive_camp_camera(game);
        if key_held(VK_NUMPAD5) { reset_fief_camera(game); reset_camp_camera(game); }
        apply_held_camera_travel(game);
    }
    let preview_input=begin_preview_page_keys(game,preview_was_active);
    let battle_scope = BattleInputScope::enter(game, desired_hidden && was_hidden);
    original(game, dt);
    drop(battle_scope);
    let preview_page_masked=preview_input.is_some();
    drop(preview_input);
    update_large_preview(game);
    update_preview_freecam(game, dt, preview_page_masked);
    update_character_preview(game);

    let keep_hidden = hidden_active();
    let desired_hidden = REQUESTED_HIDDEN.load(Ordering::Relaxed);
    if desired_hidden || keep_hidden {
        apply_admin_camera_keys_without_admin(game);
    }
    if desired_hidden && keep_hidden {
        hide_battle_slot_models(game);
        hide_battle_extra_visuals(game);
    }
    if !desired_hidden && !keep_hidden {
        PLACE_CAMERA_STATE.with(|s| s.set(PlaceCameraState::default()));
        clear_camera_reset_snapshot();
        clear_hidden_targets();
        return;
    }

    if desired_hidden && !keep_hidden {
        match apply_pref_hidden_state(game, true) {
            Ok(pref_state) => {
                UI_HIDDEN.store(true, Ordering::Relaxed);
                log_line(&format!(
                    "toggle applied hidden=true prefs noUi={} noHuds={} noUnitHuds={}",
                    pref_state.no_ui, pref_state.no_huds, pref_state.no_unit_huds
                ));
                match apply_tavern_hidden_cleanup(game, true) {
                    Ok(changed) if changed > 0 => {
                        log_line(&format!("hid {changed} Tavern target(s)"))
                    }
                    Ok(_) => {}
                    Err(err) => log_line(&format!("tavern cleanup skipped: {err}")),
                }
                match apply_dialog_hidden_state(game, true, true) {
                    Ok(true) => log_line("hid dialog window"),
                    Ok(false) => {}
                    Err(err) => log_line(&format!("dialog cleanup skipped: {err}")),
                }
            }
            Err(err) => log_line(&format!("toggle skipped: {err}")),
        }
    }
    // PlaceView (buildings, caves, tombs) does not call World.updateCamera.
    // Preserve native horizontal/pitch/zoom travel and add only height.
    update_place_camera(game, dt);
}

unsafe extern "system" fn layer_element_set_visible_detour(
    object: *mut VDynamic,
    visible: i32,
) -> i32 {
    let original_addr = ORIGINAL_LAYER_ELEMENT_SET_VISIBLE.load(Ordering::Relaxed);
    if original_addr == 0 {
        return 0;
    }
    let original: ObjectSetVisibleFn = std::mem::transmute(original_addr);
    if visible != 0
        && REQUESTED_HIDDEN.load(Ordering::Relaxed)
        && cached_target_contains(dialog_target_cache(), object as usize)
    {
        return original(object, 0);
    }
    original(object, visible)
}

unsafe extern "system" fn element_on_over_detour(object: *mut VDynamic, hovered: i32) {
    let original_addr = ORIGINAL_ELEMENT_ON_OVER.load(Ordering::Relaxed);
    if original_addr == 0 {
        return;
    }
    let original: ElementOnOverFn = std::mem::transmute(original_addr);
    if !hidden_active() {
        original(object, hovered);
        return;
    }

    let prefs_addr = PREFS_OBJECT_PTR.load(Ordering::Relaxed);
    let bool_type_addr = PREF_BOOL_TYPE_PTR.load(Ordering::Relaxed);
    if prefs_addr == 0 || bool_type_addr == 0 {
        original(object, hovered);
        return;
    }

    let Ok(api) = resolve_hashlink() else {
        original(object, hovered);
        return;
    };
    let prefs = prefs_addr as *mut VDynamic;
    let bool_type = bool_type_addr as *mut HlType;
    let hashes = hashes(api);
    let prev_no_ui = read_pref_bool(api, prefs, hashes.no_ui, bool_type);
    let prev_no_unit_huds = read_pref_bool(api, prefs, hashes.no_unit_huds, bool_type);
    if prev_no_ui || prev_no_unit_huds {
        write_pref_bool(api, prefs, hashes.no_ui, bool_type, false);
        write_pref_bool(api, prefs, hashes.no_unit_huds, bool_type, false);
        original(object, hovered);
        write_pref_bool(
            api,
            prefs,
            hashes.no_unit_huds,
            bool_type,
            prev_no_unit_huds,
        );
        write_pref_bool(api, prefs, hashes.no_ui, bool_type, prev_no_ui);
        return;
    }

    original(object, hovered);
}

unsafe extern "system" fn city_world_update_detour(object: *mut VDynamic, dt: f64) {
    let original_addr = ORIGINAL_CITY_WORLD_UPDATE.load(Ordering::Relaxed);
    if original_addr == 0 {
        return;
    }
    if REQUESTED_HIDDEN.load(Ordering::Relaxed) {
        let object_addr = object as usize;
        if CITY_WORLD_HIDDEN_OBJECT.load(Ordering::Relaxed) != object_addr {
            if let Ok(api) = resolve_hashlink() {
                if let Ok(set_visible) = resolve_object_set_visible(api) {
                    set_visible(object, 0);
                    CITY_WORLD_HIDDEN_OBJECT.store(object_addr, Ordering::Relaxed);
                }
            }
        }
        return;
    }
    CITY_WORLD_HIDDEN_OBJECT.store(0, Ordering::Relaxed);
    let original: GameUpdateFn = std::mem::transmute(original_addr);
    original(object, dt);
}

unsafe extern "system" fn fief_city_world_update_detour(object: *mut VDynamic, dt: f64) {
    let original_addr = ORIGINAL_FIEF_CITY_WORLD_UPDATE.load(Ordering::Relaxed);
    if original_addr == 0 {
        return;
    }
    if REQUESTED_HIDDEN.load(Ordering::Relaxed) {
        let object_addr = object as usize;
        if FIEF_CITY_WORLD_HIDDEN_OBJECT.load(Ordering::Relaxed) != object_addr {
            if let Ok(api) = resolve_hashlink() {
                if let Ok(set_visible) = resolve_object_set_visible(api) {
                    set_visible(object, 0);
                    FIEF_CITY_WORLD_HIDDEN_OBJECT.store(object_addr, Ordering::Relaxed);
                }
            }
        }
        return;
    }
    FIEF_CITY_WORLD_HIDDEN_OBJECT.store(0, Ordering::Relaxed);
    let original: GameUpdateFn = std::mem::transmute(original_addr);
    original(object, dt);
}

fn apply_pref_hidden_state(game: *mut VDynamic, hidden: bool) -> Result<PrefState, String> {
    let api = resolve_hashlink()?;
    set_ui_prefs(api, game, hidden)
}

fn apply_admin_camera_keys_without_admin(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else {
        return;
    };
    let hashes = hashes(api);
    let Some(world) = resolve_world_object(api, game, hashes) else {
        return;
    };
    let Some(camera_travelling) =
        dyn_get_object_loose(api, world, hashes.camera_travelling, "cameraTravelling")
    else {
        return;
    };

    if type_inherits_named(unsafe { (*world).t }, "world.World") {
        capture_camera_reset_snapshot(api, game, world);
        if key_pressed(VK_NUMPAD5) {
            reset_battle_pan(game);
            reset_fief_camera(game);
            reset_camp_camera(game);
            reset_camera_height(game);
            PITCH_OVERRIDE_WORLD.with(|state| state.set(0));
            reset_admin_camera_travel(api, hashes, world, camera_travelling);
            restore_camera_reset_snapshot(api, game, world);
            if let Err(err) = restore_freecam_follow_state(game) {
                log_line(&format!("Num5 follow restore skipped: {err}"));
            }
            return;
        }
    } else {
        clear_camera_reset_snapshot();
    }
    if key_pressed(VK_F2) {
        if let Err(err) = toggle_follow_player_for_freecam(api, game, hashes) {
            log_line(&format!("freecam follow toggle skipped: {err}"));
        }
    }
    if key_pressed(VK_NUMPAD0) {
        reset_admin_camera_travel(api, hashes, world, camera_travelling);
    }
}

fn toggle_follow_player_for_freecam(
    api: &HashLinkApi,
    game: *mut VDynamic,
    hashes: Hashes,
) -> Result<(), String> {
    let runtime = find_runtime_context(api)?;
    let prefs = resolve_prefs_object(api, &runtime, hashes)
        .ok_or_else(|| "could not resolve static PREFS object".to_string())?;
    let bool_type = resolve_pref_bool_type(api, game, prefs, hashes.follow_player, "followPlayer")
        .ok_or_else(|| "$Game.PREFS.followPlayer field missing".to_string())?;
    let current = read_pref_bool(api, prefs, hashes.follow_player, bool_type);
    if !FREECAM_FOLLOW_SNAPSHOT_VALID.swap(true, Ordering::Relaxed) {
        PREV_FOLLOW_PLAYER.store(current, Ordering::Relaxed);
    }
    write_pref_bool(api, prefs, hashes.follow_player, bool_type, !current);
    log_line(&format!("freecam followPlayer={}", !current));
    Ok(())
}

fn restore_freecam_follow_state(game: *mut VDynamic) -> Result<(), String> {
    if !FREECAM_FOLLOW_SNAPSHOT_VALID.swap(false, Ordering::Relaxed) {
        return Ok(());
    }
    let api = resolve_hashlink()?;
    let runtime = find_runtime_context(api)?;
    let hashes = hashes(api);
    let prefs = resolve_prefs_object(api, &runtime, hashes)
        .ok_or_else(|| "could not resolve static PREFS object".to_string())?;
    let bool_type = resolve_pref_bool_type(api, game, prefs, hashes.follow_player, "followPlayer")
        .ok_or_else(|| "$Game.PREFS.followPlayer field missing".to_string())?;
    write_pref_bool(
        api,
        prefs,
        hashes.follow_player,
        bool_type,
        PREV_FOLLOW_PLAYER.load(Ordering::Relaxed),
    );
    Ok(())
}

fn resolve_world_object(
    api: &HashLinkApi,
    game: *mut VDynamic,
    hashes: Hashes,
) -> Option<*mut VDynamic> {
    if game.is_null() {
        return None;
    }
    dyn_get_object(api, game, hashes.world, "world")
        .or_else(|| dyn_get_object(api, game, hashes.mode, "mode"))
}

// Num5 needs a shared snapshot: Win32 clears the low press bit on
// every GetAsyncKeyState call, including the previous held-key checks.
#[derive(Clone, Copy)]
struct CameraResetInput { down: bool, pressed: bool }
thread_local! {
    static CAMERA_RESET_INPUT: Cell<Option<CameraResetInput>> = const { Cell::new(None) };
    static LAST_CAMERA_RESET_DOWN: Cell<bool> = const { Cell::new(false) };
}
struct CameraResetInputScope;
impl CameraResetInputScope {
    fn begin() -> Self {
        let active = REQUESTED_HIDDEN.load(Ordering::Acquire) || hidden_active() || large_preview_visible();
        if active {
            let raw = unsafe { GetAsyncKeyState(VK_NUMPAD5) as u16 };
            let down = raw & 0x8000 != 0;
            let previous = LAST_CAMERA_RESET_DOWN.with(|s| s.replace(down));
            let pressed = (down && !previous) || (!down && !previous && raw & 1 != 0);
            CAMERA_RESET_INPUT.with(|s| s.set(Some(CameraResetInput { down, pressed })));
            if pressed { log_line("Num5: camera reset key detected"); }
        } else {
            LAST_CAMERA_RESET_DOWN.with(|s| s.set(false));
            CAMERA_RESET_INPUT.with(|s| s.set(None));
        }
        Self
    }
}
impl Drop for CameraResetInputScope {
    fn drop(&mut self) { CAMERA_RESET_INPUT.with(|s| s.set(None)); }
}
// Held-state sampling rather than the low-bit key-press latch.
// Opposing keys cancel and every inactive axis receives zero velocity.
fn key_held(virtual_key: i32) -> bool {
    if virtual_key == VK_NUMPAD5 {
        if let Some(input) = CAMERA_RESET_INPUT.with(Cell::get) { return input.down || input.pressed; }
    }
    unsafe { (GetAsyncKeyState(virtual_key) as u16 & 0x8000) != 0 }
}

fn held_axis(positive: i32, negative: i32) -> f64 {
    match (key_held(positive), key_held(negative)) {
        (true, false) => 1.0,
        (false, true) => -1.0,
        _ => 0.0,
    }
}

// world.World.updateCamera uses speed * 0.1 * dt for both angular
// axes and direct units * dt for translation. Keep the approved pitch
// speed as the reference for the other controls.
const CAMERA_ANGULAR_TRAVEL_SPEED: f64 = 1.2;
const CAMERA_ANGULAR_RATE: f64 = CAMERA_ANGULAR_TRAVEL_SPEED * 0.1;

fn camera_translation_rate(api: &HashLinkApi, world: *mut VDynamic) -> f64 {
    let Some((_, pos, target, _)) = height_camera_vectors(api, world) else {
        return 4.0;
    };
    let mut distance_squared = 0.0;
    for name in ["x", "y", "z"] {
        let key = hash(api, name);
        for vector in [pos, target] {
            let Some(ty) = lookup_field_type(unsafe { (*vector).t }, key, name) else {
                return 4.0;
            };
            if unsafe { (*ty).kind } != 6 { return 4.0; }
        }
        let delta = unsafe { (api.dyn_getd)(pos, key) - (api.dyn_getd)(target, key) };
        distance_squared += delta * delta;
    }
    let distance = distance_squared.sqrt();
    if !distance.is_finite() || distance < 0.001 { return 4.0; }
    // A movement through 0.12 times the current orbit radius per
    // second approximates the reference angular motion.
    (distance * CAMERA_ANGULAR_RATE).clamp(0.5, 40.0)
}

fn camera_zoom_travel_rate(api: &HashLinkApi, world: *mut VDynamic) -> f64 {
    // The game computes orbit scale as 1 - 0.5 * (effectiveZoom + adminZoom).
    // Aim for the same fractional change in distance as the angular rate.
    let mouse = unsafe { (api.dyn_getd)(world, hash(api, "mouseZoom")) };
    let admin = unsafe { (api.dyn_getd)(world, hash(api, "adminZoom")) };
    let angle_zoom = pitch_angle_object(api, world)
        .map(|angle| unsafe { (api.dyn_getd)(angle, hash(api, "zoom")) })
        .unwrap_or(0.0);
    if !mouse.is_finite() || !admin.is_finite() || !angle_zoom.is_finite() {
        return CAMERA_ANGULAR_TRAVEL_SPEED;
    }
    let effective = if angle_zoom == 0.0 { mouse } else { mouse.max(angle_zoom) };
    let scale = (1.0 - 0.5 * (effective + admin)).clamp(0.15, 2.0);
    (CAMERA_ANGULAR_RATE * 20.0 * scale).clamp(0.36, 4.8)
}

fn apply_held_camera_travel(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else { return; };
    let h = hashes(api);
    let Some(world) = resolve_world_object(api, game, h) else { return; };
    if !type_inherits_named(unsafe { (*world).t }, "world.World") { return; }
    let Some(travel) = dyn_get_object_loose(api, world, h.camera_travelling, "cameraTravelling") else { return; };

    if key_held(VK_NUMPAD0) || key_held(VK_NUMPAD5) {
        reset_admin_camera_travel(api, h, world, travel);
        return;
    }

    // The Fief overview uses a separate scripted camera, not World.updateCamera.
    if ORIGINAL_FIEF_CAMERA.load(Ordering::Acquire) != 0 && active_fief(api, game).is_some() {
        reset_admin_camera_travel(api, h, world, travel);
        return;
    }
    // Camp, Tavern and Battle use the opposite pitch direction.
    // Keep World and Fief bindings as they were.
    let reverse_pitch = active_camp(api, game).is_some() || active_battle(api, game).is_some();
    let pitch = held_axis(VK_NUMPAD9, VK_NUMPAD7) * CAMERA_ANGULAR_TRAVEL_SPEED
        * if reverse_pitch { -1.0 } else { 1.0 };
    if pitch != 0.0 && ORIGINAL_PITCH_INPUT.load(Ordering::Acquire) != 0 {
        if PITCH_OVERRIDE_WORLD.with(|state| state.replace(world as usize)) != world as usize {
            PITCH_LIMIT_REPORTED.with(|state| state.set(false));
        }
    }
    write_number_field(api, world, h.pitch_travelling_speed, pitch);
    write_number_field(api, world, h.rotation_travelling_speed, held_axis(VK_NUMPAD1, VK_NUMPAD3) * CAMERA_ANGULAR_TRAVEL_SPEED);
    // Camp has its own persistent zoom and XY translation. Do not feed
    // the same keys into the vanilla camp's temporary/admin-only path.
    if active_camp(api, game).is_some() {
        write_number_field(api, world, h.zoom_travelling_speed, 0.0);
        write_number_field(api, travel, h.dx, 0.0);
        write_number_field(api, travel, h.dy, 0.0);
        return;
    }
    let zoom = held_axis(VK_NUMPAD_ADD, VK_NUMPAD_SUBTRACT);
    write_number_field(api, world, h.zoom_travelling_speed, if zoom == 0.0 { 0.0 } else { zoom * camera_zoom_travel_rate(api, world) });
    if ORIGINAL_BATTLE_PAN.load(Ordering::Acquire) != 0 && active_battle(api, game).is_some() {
        write_number_field(api, travel, h.dx, 0.0);
        write_number_field(api, travel, h.dy, 0.0);
        return;
    }
    let x = held_axis(VK_NUMPAD6, VK_NUMPAD4);
    let y = held_axis(VK_NUMPAD2, VK_NUMPAD8);
    let rate = if x == 0.0 && y == 0.0 { 0.0 } else { camera_translation_rate(api, world) };
    let diagonal = if x != 0.0 && y != 0.0 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
    write_number_field(api, travel, h.dx, x * rate * diagonal);
    write_number_field(api, travel, h.dy, y * rate * diagonal);
}

fn stop_held_camera_travel(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else { return; };
    let h = hashes(api);
    let Some(world) = resolve_world_object(api, game, h) else { return; };
    if !type_inherits_named(unsafe { (*world).t }, "world.World") { return; }
    if let Some(travel) = dyn_get_object_loose(api, world, h.camera_travelling, "cameraTravelling") {
        reset_admin_camera_travel(api, h, world, travel);
    }
}

fn reset_admin_camera_travel(
    api: &HashLinkApi,
    hashes: Hashes,
    world: *mut VDynamic,
    camera_travelling: *mut VDynamic,
) {
    write_number_field(api, world, hashes.zoom_travelling_speed, 0.0);
    write_number_field(api, world, hashes.pitch_travelling_speed, 0.0);
    write_number_field(api, world, hashes.rotation_travelling_speed, 0.0);
    write_number_field(api, camera_travelling, hashes.dx, 0.0);
    write_number_field(api, camera_travelling, hashes.dy, 0.0);
}

fn write_number_field(api: &HashLinkApi, object: *mut VDynamic, field_hash: i32, value: f64) {
    unsafe {
        (api.dyn_setd)(object, field_hash, value);
    }
}

fn key_pressed(virtual_key: i32) -> bool {
    if virtual_key == VK_NUMPAD5 {
        if let Some(input) = CAMERA_RESET_INPUT.with(Cell::get) { return input.pressed; }
    }
    unsafe { (GetAsyncKeyState(virtual_key) as u16 & 0x0001) != 0 }
}

fn apply_tavern_hidden_cleanup(game: *mut VDynamic, log_targets: bool) -> Result<usize, String> {
    let api = resolve_hashlink()?;
    let targets = match gather_tavern_targets(api, game) {
        Ok(targets) => targets,
        Err(err) => {
            if log_targets {
                log_line(&format!("tavern target gather skipped: {err}"));
            }
            clear_hidden_targets();
            return Ok(0);
        }
    };
    if targets.is_empty() {
        clear_hidden_targets();
        return Ok(0);
    }
    store_hidden_targets(&targets);
    apply_visibility_to_targets(api, &targets, false, log_targets)
}

fn restore_tavern_hidden_state(game: *mut VDynamic) -> Result<usize, String> {
    let api = resolve_hashlink()?;
    let regions = collect_regions();
    let mut targets = load_valid_cached_targets(&regions);
    if let Ok(current_targets) = gather_tavern_targets(api, game) {
        targets = merge_targets(targets, current_targets);
    } else {
        log_line("tavern show gather skipped");
    }
    let changed = if targets.is_empty() {
        0
    } else {
        apply_visibility_to_targets(api, &targets, true, true)?
    };
    clear_hidden_targets();
    Ok(changed)
}

fn apply_dialog_hidden_state(
    game: *mut VDynamic,
    hidden: bool,
    log_targets: bool,
) -> Result<bool, String> {
    let api = resolve_hashlink()?;
    let mut targets = Vec::new();
    if let Some(dialog) = find_dialog_window(api, game)? {
        targets.push(UiTarget {
            label: "mode.currentWindow.dialog",
            object: dialog,
            kind: VisualKind::H2d,
        });
    }
    targets.extend(find_leave_button_targets(api, game)?);
    targets.extend(find_scene_exit_targets(api, game)?);
    if targets.is_empty() {
        if hidden {
            clear_dialog_targets();
        }
        return Ok(false);
    }

    if hidden {
        store_dialog_targets(&targets);
    }

    let changed = apply_visibility_to_targets(api, &targets, !hidden, log_targets)?;
    if changed > 0 && log_targets {
        log_line(&format!(
            "dialog/leave visibility set to {}",
            if hidden { 0 } else { 1 }
        ));
    }
    Ok(true)
}

fn merge_targets(mut existing: Vec<UiTarget>, extra: Vec<UiTarget>) -> Vec<UiTarget> {
    let mut seen: HashSet<usize> = existing
        .iter()
        .map(|target| target.object as usize)
        .collect();
    for target in extra {
        if seen.insert(target.object as usize) {
            existing.push(target);
        }
    }
    existing
}

fn restore_pref_state(game: *mut VDynamic) -> Result<PrefState, String> {
    let api = resolve_hashlink()?;
    set_ui_prefs(api, game, false)
}

fn hidden_active() -> bool {
    UI_HIDDEN.load(Ordering::Relaxed) || PREFS_SNAPSHOT_VALID.load(Ordering::Relaxed)
}
fn apply_visibility_to_targets(
    api: &HashLinkApi,
    targets: &[UiTarget],
    visible: bool,
    log_targets: bool,
) -> Result<usize, String> {
    let set_visible_2d = resolve_object_set_visible(api)?;
    let set_visible_3d = resolve_scene_object_set_visible(api)?;
    let set_visible_layer = resolve_layer_element_set_visible(api)?;
    let mut changed = 0usize;
    let hashes = if log_targets { Some(hashes(api)) } else { None };
    for target in targets {
        let (before_visible, visible_type) = if let Some(hashes) = hashes {
            let visible_type =
                lookup_field_type(unsafe { (*target.object).t }, hashes.visible, "visible")
                    .ok_or_else(|| format!("{} is missing a visible field", target.label))?;
            let before_visible =
                unsafe { (api.dyn_geti)(target.object, hashes.visible, visible_type) };
            (Some(before_visible), Some(visible_type))
        } else {
            (None, None)
        };
        match target.kind {
            VisualKind::H2d => unsafe {
                if type_inherits_named((*target.object).t, "ui.comp.LayerElement") {
                    set_visible_layer(target.object, if visible { 1 } else { 0 });
                } else {
                    set_visible_2d(target.object, if visible { 1 } else { 0 });
                }
            },
            VisualKind::H3d => unsafe {
                set_visible_3d(target.object, if visible { 1 } else { 0 });
            },
        }
        if let (Some(hashes), Some(before_visible), Some(visible_type)) =
            (hashes, before_visible, visible_type)
        {
            let after_visible =
                unsafe { (api.dyn_geti)(target.object, hashes.visible, visible_type) };
            log_line(&format!(
                "calling {:?}.set_visible on {} visible {}->{}",
                target.kind, target.label, before_visible, after_visible
            ));
        }
        changed += 1;
    }
    Ok(changed)
}

fn hidden_target_cache() -> &'static Mutex<Vec<CachedTarget>> {
    HIDDEN_TARGET_CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

fn dialog_target_cache() -> &'static Mutex<Vec<CachedTarget>> {
    DIALOG_TARGET_CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

fn store_hidden_targets(targets: &[UiTarget]) {
    if let Ok(mut cache) = hidden_target_cache().lock() {
        cache.clear();
        cache.extend(targets.iter().map(|target| CachedTarget {
            label: target.label,
            object: target.object as usize,
            kind: target.kind,
        }));
    }
}

fn store_dialog_targets(targets: &[UiTarget]) {
    if let Ok(mut cache) = dialog_target_cache().lock() {
        cache.clear();
        cache.extend(targets.iter().map(|target| CachedTarget {
            label: target.label,
            object: target.object as usize,
            kind: target.kind,
        }));
    }
}

fn clear_hidden_targets() {
    if let Ok(mut cache) = hidden_target_cache().lock() {
        cache.clear();
    }
}

fn clear_dialog_targets() {
    if let Ok(mut cache) = dialog_target_cache().lock() {
        cache.clear();
    }
}

fn cached_target_contains(cache_ref: &Mutex<Vec<CachedTarget>>, address: usize) -> bool {
    let Ok(cache) = cache_ref.lock() else {
        return false;
    };
    cache.iter().any(|target| target.object == address)
}

fn load_valid_cached_targets(regions: &[MemoryRegion]) -> Vec<UiTarget> {
    load_valid_cached_targets_from(hidden_target_cache(), regions)
}

fn load_valid_cached_targets_from(
    cache_ref: &Mutex<Vec<CachedTarget>>,
    regions: &[MemoryRegion],
) -> Vec<UiTarget> {
    let Ok(cache) = cache_ref.lock() else {
        return Vec::new();
    };

    cache
        .iter()
        .filter_map(|target| {
            if is_valid_dynamic_object(regions, target.object) {
                Some(UiTarget {
                    label: target.label,
                    object: target.object as *mut VDynamic,
                    kind: target.kind,
                })
            } else {
                None
            }
        })
        .collect()
}

fn is_valid_dynamic_object(regions: &[MemoryRegion], address: usize) -> bool {
    if !is_range_readable(regions, address, size_of::<VDynamic>()) {
        return false;
    }
    let ty = unsafe { (*(address as *const VDynamic)).t as usize };
    if ty == 0 || !is_range_readable(regions, ty, size_of::<HlType>()) {
        return false;
    }
    let kind = unsafe { (*(ty as *const HlType)).kind };
    matches!(kind, TYPE_KIND_OBJ | TYPE_KIND_STRUCT)
}

fn ensure_game_update_detour(api: &HashLinkApi) -> Result<HookSite, String> {
    if DETOUR_INSTALLED.load(Ordering::Relaxed) {
        return Ok(HookSite {
            start: GAME_UPDATE_TARGET.load(Ordering::Relaxed) as usize,
        });
    }

    let site = find_game_update_site(api)?;
    log_line(&format!(
        "installing detour at {:p}",
        site.start as *const u8
    ));
    let trampoline = install_detour(site.start, game_update_detour as *const c_void)?;
    ORIGINAL_GAME_UPDATE.store(trampoline as isize, Ordering::Relaxed);
    GAME_UPDATE_TARGET.store(site.start as isize, Ordering::Relaxed);
    Ok(site)
}

fn ensure_layer_element_visible_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_LAYER_ELEMENT_SET_VISIBLE.load(Ordering::Relaxed) != 0 {
        return Ok(());
    }
    let site = resolve_layer_element_set_visible(api)?;
    let target = site as usize;
    log_line(&format!(
        "installing LayerElement.set_visible detour at {:p}",
        target as *const u8
    ));
    let trampoline = install_detour(target, layer_element_set_visible_detour as *const c_void)?;
    ORIGINAL_LAYER_ELEMENT_SET_VISIBLE.store(trampoline as isize, Ordering::Relaxed);
    Ok(())
}

fn ensure_element_on_over_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_ELEMENT_ON_OVER.load(Ordering::Relaxed) != 0 {
        return Ok(());
    }
    let site = resolve_element_on_over(api)?;
    let target = site as usize;
    log_line(&format!(
        "installing ent.p.Element.onOver detour at {:p}",
        target as *const u8
    ));
    let trampoline = install_detour(target, element_on_over_detour as *const c_void)?;
    ORIGINAL_ELEMENT_ON_OVER.store(trampoline as isize, Ordering::Relaxed);
    Ok(())
}

fn ensure_city_world_update_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_CITY_WORLD_UPDATE.load(Ordering::Relaxed) != 0 {
        return Ok(());
    }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "ui.win.CityWorld", "update")
        .ok_or_else(|| "could not locate ui.win.CityWorld.update".to_string())?;
    log_line(&format!(
        "installing CityWorld.update detour at {:p}",
        site.start as *const u8
    ));
    let trampoline = install_detour(site.start, city_world_update_detour as *const c_void)?;
    ORIGINAL_CITY_WORLD_UPDATE.store(trampoline as isize, Ordering::Relaxed);
    Ok(())
}

fn ensure_fief_city_world_update_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_FIEF_CITY_WORLD_UPDATE.load(Ordering::Relaxed) != 0 {
        return Ok(());
    }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "ui.win.fief.FiefCityWorld", "update")
        .ok_or_else(|| "could not locate ui.win.fief.FiefCityWorld.update".to_string())?;
    log_line(&format!(
        "installing FiefCityWorld.update detour at {:p}",
        site.start as *const u8
    ));
    let trampoline = install_detour(site.start, fief_city_world_update_detour as *const c_void)?;
    ORIGINAL_FIEF_CITY_WORLD_UPDATE.store(trampoline as isize, Ordering::Relaxed);
    Ok(())
}

fn find_game_update_site(api: &HashLinkApi) -> Result<HookSite, String> {
    let runtime = find_runtime_context(api)?;
    log_line(&format!(
        "resolved runtime context main={:p} code={:p} module={:p}",
        runtime.main_context as *const u8, runtime.code as *const u8, runtime.module as *const u8
    ));
    find_method_site_from_metadata(&runtime, "Game", "update")
        .ok_or_else(|| "could not locate Game.update in validated HashLink metadata".to_string())
}

fn find_method_site_from_metadata(
    runtime: &RuntimeContext,
    owner_type_name: &str,
    field_name_wanted: &str,
) -> Option<HookSite> {
    let regions = collect_regions();
    let code = CodeMetadata::read(&regions, runtime.code)?;
    let table_len = code.nfunctions.checked_add(code.nnatives)?;
    let functions_ptrs = read_usize_if_readable(&regions, runtime.module.checked_add(HL_MODULE_FUNCTIONS_PTRS_OFFSET)?)?;
    let functions_indexes = read_usize_if_readable(&regions, runtime.module.checked_add(HL_MODULE_FUNCTIONS_INDEXES_OFFSET)?)?;
    if !is_range_readable(&regions, functions_ptrs, table_len.checked_mul(size_of::<usize>())?)
        || !is_range_readable(&regions, functions_indexes, table_len.checked_mul(size_of::<i32>())?) { return None; }

    for metadata_index in 0..code.nfunctions {
        let (findex, obj, field) = if code.version == 7 {
            let f = unsafe { &*(code.functions as *const HlFunctionV7).add(metadata_index) };
            (f.findex, f.obj, f.field_name)
        } else {
            let f = unsafe { &*(code.functions as *const HlFunction).add(metadata_index) };
            (f.findex, f.obj, f.field_name)
        };
        if findex < 0 || findex as usize >= table_len || obj.is_null() || field.is_null()
            || !is_range_readable(&regions, obj as usize, size_of::<HlTypeObj>()) { continue; }
        let owner = unsafe { (*obj).name };
        // Require bounded, readable UTF16 buffers. Some non-method entries
        // use the union member as a reference to another function.
        let name_matches = |p: *const u16, wanted: &str| {
            let n = wanted.encode_utf16().count();
            if p.is_null() || !is_range_readable(&regions, p as usize, (n+1)*2) { return false; }
            let buf = unsafe { slice::from_raw_parts(p, n+1) };
            buf[n] == 0 && buf[..n].iter().copied().eq(wanted.encode_utf16())
        };
        if !name_matches(owner, owner_type_name) || !name_matches(field, field_name_wanted) { continue; }
        let index = findex as usize;
        if read_i32_if_readable(&regions, functions_indexes + index * size_of::<i32>())? != metadata_index as i32 { continue; }
        let entry = read_usize_if_readable(&regions, functions_ptrs + index * size_of::<usize>())?;
        if entry != 0 && is_range_readable(&regions, entry, 64) {
            log_line(&format!("located {}.{} via HLB{} metadata function={} entry={:p}",
                owner_type_name, field_name_wanted, code.version, index, entry as *const u8));
            return Some(HookSite { start: entry });
        }
    }
    None
}

fn resolve_object_set_visible(api: &HashLinkApi) -> Result<ObjectSetVisibleFn, String> {
    let existing = OBJECT_SET_VISIBLE.load(Ordering::Relaxed);
    if existing != 0 {
        return Ok(unsafe { std::mem::transmute::<isize, ObjectSetVisibleFn>(existing) });
    }

    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "h2d.Object", "set_visible")
        .ok_or_else(|| "could not locate h2d.Object.set_visible".to_string())?;
    OBJECT_SET_VISIBLE.store(site.start as isize, Ordering::Relaxed);
    Ok(unsafe { std::mem::transmute::<usize, ObjectSetVisibleFn>(site.start) })
}

fn resolve_scene_object_set_visible(api: &HashLinkApi) -> Result<ObjectSetVisibleFn, String> {
    let existing = SCENE_OBJECT_SET_VISIBLE.load(Ordering::Relaxed);
    if existing != 0 {
        return Ok(unsafe { std::mem::transmute::<isize, ObjectSetVisibleFn>(existing) });
    }

    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "h3d.scene.Object", "set_visible")
        .ok_or_else(|| "could not locate h3d.scene.Object.set_visible".to_string())?;
    SCENE_OBJECT_SET_VISIBLE.store(site.start as isize, Ordering::Relaxed);
    Ok(unsafe { std::mem::transmute::<usize, ObjectSetVisibleFn>(site.start) })
}

fn resolve_layer_element_set_visible(api: &HashLinkApi) -> Result<ObjectSetVisibleFn, String> {
    let existing = LAYER_ELEMENT_SET_VISIBLE.load(Ordering::Relaxed);
    if existing != 0 {
        return Ok(unsafe { std::mem::transmute::<isize, ObjectSetVisibleFn>(existing) });
    }

    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "ui.comp.LayerElement", "set_visible")
        .ok_or_else(|| "could not locate ui.comp.LayerElement.set_visible".to_string())?;
    LAYER_ELEMENT_SET_VISIBLE.store(site.start as isize, Ordering::Relaxed);
    Ok(unsafe { std::mem::transmute::<usize, ObjectSetVisibleFn>(site.start) })
}

fn resolve_element_on_over(api: &HashLinkApi) -> Result<ElementOnOverFn, String> {
    let existing = ELEMENT_ON_OVER.load(Ordering::Relaxed);
    if existing != 0 {
        return Ok(unsafe { std::mem::transmute::<isize, ElementOnOverFn>(existing) });
    }

    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "ent.p.Element", "onOver")
        .ok_or_else(|| "could not locate ent.p.Element.onOver".to_string())?;
    ELEMENT_ON_OVER.store(site.start as isize, Ordering::Relaxed);
    Ok(unsafe { std::mem::transmute::<usize, ElementOnOverFn>(site.start) })
}

fn set_ui_prefs(api: &HashLinkApi, game: *mut VDynamic, hidden: bool) -> Result<PrefState, String> {
    let runtime = find_runtime_context(api)?;
    let hashes = hashes(api);
    let prefs = resolve_prefs_object(api, &runtime, hashes)
        .ok_or_else(|| "could not resolve static PREFS object".to_string())?;
    let Some(bool_type) = resolve_pref_bool_type(api, game, prefs, hashes.no_ui, "noUi") else {
        log_line(&format!(
            "$Game.PREFS fields visible to runtime: {}",
            describe_field_names(unsafe { (*prefs).t })
        ));
        return Err(
            "$Game.PREFS.noUi field missing and no bool type fallback available".to_string(),
        );
    };

    PREFS_OBJECT_PTR.store(prefs as isize, Ordering::Relaxed);
    PREF_BOOL_TYPE_PTR.store(bool_type as isize, Ordering::Relaxed);

    if hidden && !PREFS_SNAPSHOT_VALID.swap(true, Ordering::Relaxed) {
        PREV_NO_UI.store(
            read_pref_bool(api, prefs, hashes.no_ui, bool_type),
            Ordering::Relaxed,
        );
        PREV_NO_HUDS.store(
            read_pref_bool(api, prefs, hashes.no_huds, bool_type),
            Ordering::Relaxed,
        );
        PREV_NO_UNIT_HUDS.store(
            read_pref_bool(api, prefs, hashes.no_unit_huds, bool_type),
            Ordering::Relaxed,
        );
        log_line("captured previous UI pref snapshot");
    }

    let target = if hidden {
        PrefState {
            no_ui: true,
            no_huds: true,
            no_unit_huds: true,
        }
    } else {
        let restore = if PREFS_SNAPSHOT_VALID.load(Ordering::Relaxed) {
            PrefState {
                no_ui: PREV_NO_UI.load(Ordering::Relaxed),
                no_huds: PREV_NO_HUDS.load(Ordering::Relaxed),
                no_unit_huds: PREV_NO_UNIT_HUDS.load(Ordering::Relaxed),
            }
        } else {
            PrefState {
                no_ui: false,
                no_huds: false,
                no_unit_huds: false,
            }
        };
        PREFS_SNAPSHOT_VALID.store(false, Ordering::Relaxed);
        restore
    };

    write_pref_bool(api, prefs, hashes.no_ui, bool_type, target.no_ui);
    write_pref_bool(api, prefs, hashes.no_huds, bool_type, target.no_huds);
    write_pref_bool(
        api,
        prefs,
        hashes.no_unit_huds,
        bool_type,
        target.no_unit_huds,
    );

    Ok(PrefState {
        no_ui: read_pref_bool(api, prefs, hashes.no_ui, bool_type),
        no_huds: read_pref_bool(api, prefs, hashes.no_huds, bool_type),
        no_unit_huds: read_pref_bool(api, prefs, hashes.no_unit_huds, bool_type),
    })
}

fn resolve_pref_bool_type(
    api: &HashLinkApi,
    game: *mut VDynamic,
    prefs: *mut VDynamic,
    field_hash: i32,
    field_name: &str,
) -> Option<*mut HlType> {
    lookup_field_type(unsafe { (*prefs).t }, field_hash, field_name)
        .or_else(|| lookup_field_type_by_hash(unsafe { (*prefs).t }, field_hash))
        .or_else(|| resolve_bool_type_from_game(api, game))
}

fn read_pref_bool(
    api: &HashLinkApi,
    prefs: *mut VDynamic,
    field_hash: i32,
    bool_type: *mut HlType,
) -> bool {
    unsafe { (api.dyn_geti)(prefs, field_hash, bool_type) != 0 }
}

fn write_pref_bool(
    api: &HashLinkApi,
    prefs: *mut VDynamic,
    field_hash: i32,
    bool_type: *mut HlType,
    value: bool,
) {
    unsafe {
        (api.dyn_seti)(prefs, field_hash, bool_type, if value { 1 } else { 0 });
    }
}

fn resolve_bool_type_from_game(api: &HashLinkApi, game: *mut VDynamic) -> Option<*mut HlType> {
    let hashes = hashes(api);
    let global_ui = dyn_get_object(api, game, hashes.global_ui, "globalUI")?;
    let root = dyn_get_object(api, global_ui, hashes.root, "root")?;
    let bool_type = lookup_field_type(unsafe { (*root).t }, hashes.visible, "visible")?;
    log_line("using h2d.Object.visible type as bool fallback for PREFS.noUi");
    Some(bool_type)
}

fn resolve_prefs_object(
    api: &HashLinkApi,
    runtime: &RuntimeContext,
    hashes: Hashes,
) -> Option<*mut VDynamic> {
    for owner in ["$Game", "Game", "$Main", "Main"] {
        if let Some(static_obj) = resolve_static_object(runtime, owner) {
            if let Some(prefs) = dyn_get_object(api, static_obj, hashes.prefs, "PREFS") {
                log_line(&format!("resolved {owner}.PREFS"));
                return Some(prefs);
            }
        }
    }
    None
}

// Locate typed static globals via the module's globals table. This
// avoids both the old hardcoded Key index and HLB7's changed type array.
fn resolve_named_global_slot(runtime: &RuntimeContext, regions: &[MemoryRegion], owner: &str) -> Option<usize> {
    let code = CodeMetadata::read(regions, runtime.code)?;
    let size = read_i32_if_readable(regions, runtime.module.checked_add(0x0C)?)?;
    let indices = read_usize_if_readable(regions, runtime.module.checked_add(0x10)?)?;
    let base = read_usize_if_readable(regions, runtime.module.checked_add(0x18)?)?;
    if size <= 0 || indices == 0 || base == 0 { return None; }
    if !is_range_readable(regions, indices, code.nglobals.checked_mul(4)?) { return None; }
    let mut found = None;
    for index in 0..code.nglobals {
        let ty = read_usize_if_readable(regions, code.globals + index * size_of::<usize>())?;
        if !is_range_readable(regions, ty, size_of::<HlType>()) { continue; }
        let ty = ty as *mut HlType;
        if !matches!(unsafe { (*ty).kind }, TYPE_KIND_OBJ | TYPE_KIND_STRUCT) { continue; }
        let obj = unsafe { (*ty).data as *mut HlTypeObj };
        if !is_range_readable(regions, obj as usize, size_of::<HlTypeObj>()) { continue; }
        let p = unsafe { (*obj).name };
        let n = owner.encode_utf16().count();
        if p.is_null() || !is_range_readable(regions, p as usize, (n+1)*2) { continue; }
        let buf = unsafe { slice::from_raw_parts(p, n+1) };
        if buf[n] != 0 || !buf[..n].iter().copied().eq(owner.encode_utf16()) { continue; }
        let off = read_i32_if_readable(regions, indices + index*4)?;
        if off < 0 || (off as usize).checked_add(size_of::<usize>())? > size as usize { continue; }
        let slot = base.checked_add(off as usize)?;
        let value = read_usize_if_readable(regions, slot)?;
        if !is_valid_dynamic_object(regions, value) { continue; }
        if unsafe { (*(value as *mut VDynamic)).t } != ty { continue; }
        if found.is_some() && found != Some(slot) { return None; }
        found = Some(slot);
    }
    found
}
fn resolve_static_object(runtime: &RuntimeContext, owner_type_name: &str) -> Option<*mut VDynamic> {
    let regions = collect_regions();
    let slot = resolve_named_global_slot(runtime, &regions, owner_type_name)?;
    let value = read_usize_if_readable(&regions, slot)?;
    log_line(&format!("resolved static object {} via typed global at {:p}", owner_type_name, value as *const u8));
    Some(value as *mut VDynamic)
}

fn static_type_name_matches(actual: &str, expected: &str) -> bool {
    actual == expected || actual.trim_start_matches('$') == expected.trim_start_matches('$')
}

fn install_detour(target: usize, detour: *const c_void) -> Result<usize, String> {
    let modern = NEW_HASHLINK_RUNTIME.load(Ordering::Acquire);
    let patch_len = if modern {
        // A new JIT can emit different prologues. Do not copy branches or
        // RIP-relative instructions verbatim into an unrelated allocation.
        let regions = collect_regions();
        if !is_range_readable(&regions, target, 64) {
            return Err("HLB7 hook entry is not readable".to_string());
        }
        let bytes = unsafe { slice::from_raw_parts(target as *const u8, 64) };
        let mut decoder = Decoder::with_ip(64, bytes, target as u64, DecoderOptions::NONE);
        let mut len = 0;
        while len < PATCH_JUMP_SIZE && decoder.can_decode() {
            let ins = decoder.decode();
            if ins.is_invalid() || ins.is_ip_rel_memory_operand() ||
                ins.flow_control() != iced_x86::FlowControl::Next {
                return Err(format!("HLB7 hook refused non-relocatable prologue at {:p}", target as *const u8));
            }
            len += ins.len();
        }
        if len < PATCH_JUMP_SIZE { return Err("HLB7 hook entry too short".to_string()); }
        len
    } else { decode_patch_len(target)? };
    log_line(&format!(
        "decoded patch length={} at {:p}",
        patch_len, target as *const u8
    ));
    let trampoline_size = patch_len + if modern { 14 } else { PATCH_JUMP_SIZE };
    let trampoline = unsafe {
        VirtualAlloc(
            null_mut(),
            trampoline_size,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        )
    } as *mut u8;
    if trampoline.is_null() {
        return Err(format!("VirtualAlloc for trampoline failed: {}", unsafe {
            GetLastError()
        }));
    }
    log_line(&format!(
        "allocated trampoline at {trampoline:p} size={trampoline_size}"
    ));

    unsafe {
        copy_nonoverlapping(target as *const u8, trampoline, patch_len);
        if modern {
            // RIP-indirect jump back preserves registers modified by the
            // original prologue, including RAX.
            let tail = trampoline.add(patch_len);
            copy_nonoverlapping([0xFFu8, 0x25, 0, 0, 0, 0].as_ptr(), tail, 6);
            std::ptr::write_unaligned(tail.add(6) as *mut u64, (target + patch_len) as u64);
            FlushInstructionCache(GetCurrentProcess(), trampoline as *const c_void, trampoline_size);
        } else {
            write_abs_jump(trampoline.add(patch_len), (target + patch_len) as *const c_void);
        }
    }

    let suspended = suspend_other_threads()?;
    log_line(&format!(
        "suspended {} peer threads for patch",
        suspended.len()
    ));
    let patch_result = patch_code(target as *mut u8, patch_len, detour);
    resume_threads(&suspended);
    patch_result?;

    Ok(trampoline as usize)
}

fn decode_patch_len(target: usize) -> Result<usize, String> {
    let bytes = unsafe { slice::from_raw_parts(target as *const u8, 64) };
    let mut decoder = Decoder::with_ip(64, bytes, target as u64, DecoderOptions::NONE);
    let mut total_len = 0usize;
    while decoder.can_decode() && total_len < PATCH_JUMP_SIZE {
        let instruction = decoder.decode();
        let len = instruction.len();
        if len == 0 {
            break;
        }
        total_len += len;
    }
    if total_len < PATCH_JUMP_SIZE {
        Err(format!(
            "could not decode enough instructions for detour at {:p}",
            target as *const u8
        ))
    } else {
        Ok(total_len)
    }
}

fn patch_code(target: *mut u8, patch_len: usize, detour: *const c_void) -> Result<(), String> {
    let mut old_protect = 0u32;
    let ok = unsafe {
        VirtualProtect(
            target as *const c_void,
            patch_len,
            PAGE_EXECUTE_READWRITE,
            &mut old_protect,
        )
    };
    if ok == 0 {
        return Err(format!("VirtualProtect failed: {}", unsafe {
            GetLastError()
        }));
    }

    unsafe {
        write_abs_jump(target, detour);
        for index in PATCH_JUMP_SIZE..patch_len {
            *target.add(index) = 0x90;
        }
        FlushInstructionCache(GetCurrentProcess(), target as *const c_void, patch_len);
    }

    let mut restored = 0u32;
    unsafe {
        VirtualProtect(
            target as *const c_void,
            patch_len,
            old_protect,
            &mut restored,
        );
    }
    Ok(())
}

unsafe fn write_abs_jump(target: *mut u8, destination: *const c_void) {
    *target.add(0) = 0x48;
    *target.add(1) = 0xB8;
    std::ptr::write_unaligned(target.add(2) as *mut u64, destination as usize as u64);
    *target.add(10) = 0xFF;
    *target.add(11) = 0xE0;
}

fn suspend_other_threads() -> Result<Vec<HANDLE>, String> {
    let current_pid = unsafe { GetCurrentProcessId() };
    let current_tid = unsafe { GetCurrentThreadId() };
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(format!(
            "CreateToolhelp32Snapshot(threads) failed: {}",
            unsafe { GetLastError() }
        ));
    }
    let _snapshot = HandleGuard(snapshot);

    let mut entry: THREADENTRY32 = unsafe { zeroed() };
    entry.dwSize = size_of::<THREADENTRY32>() as u32;
    let mut handles = Vec::new();

    let mut ok = unsafe { Thread32First(snapshot, &mut entry) };
    while ok != 0 {
        if entry.th32OwnerProcessID == current_pid && entry.th32ThreadID != current_tid {
            let handle = unsafe {
                OpenThread(
                    THREAD_SUSPEND_RESUME | THREAD_QUERY_INFORMATION,
                    0,
                    entry.th32ThreadID,
                )
            };
            if !handle.is_null() {
                unsafe {
                    SuspendThread(handle);
                }
                handles.push(handle);
            }
        }
        ok = unsafe { Thread32Next(snapshot, &mut entry) };
    }

    Ok(handles)
}

fn resume_threads(handles: &[HANDLE]) {
    for handle in handles {
        if !handle.is_null() {
            unsafe {
                ResumeThread(*handle);
                CloseHandle(*handle);
            }
        }
    }
}

// Read snapshots via the OS instead of dereferencing every address in
// the game's writable heaps while the allocator is active.
fn scan_runtime_words(regions: &[MemoryRegion], needle: usize, mut visit: impl FnMut(usize) -> bool) {
    const CHUNK: usize = 1024 * 1024;
    let mut buffer = vec![0u8; CHUNK];
    for region in regions.iter().filter(|r| r.readable && r.writable) {
        let mut offset = 0usize;
        while offset < region.size {
            let count = (region.size-offset).min(CHUNK);
            let mut got = 0usize;
            let ok = unsafe { ReadProcessMemory(GetCurrentProcess(),
                (region.base+offset) as *const c_void, buffer.as_mut_ptr() as *mut c_void, count, &mut got) };
            if ok != 0 && got == count {
                for (i,word) in buffer[..count].chunks_exact(size_of::<usize>()).enumerate() {
                    if usize::from_le_bytes(word.try_into().expect("native word")) == needle
                        && visit(region.base+offset+i*size_of::<usize>()) { return; }
                }
            }
            offset += count;
        }
    }
}
fn describe_runtime_candidate(regions: &[MemoryRegion], address: usize) {
    let code = read_usize_if_readable(regions, address+8).unwrap_or(0);
    let module = read_usize_if_readable(regions, address+16).unwrap_or(0);
    let version = read_i32_if_readable(regions, code);
    let header: Vec<String> = (0..24).map(|i|
        read_i32_if_readable(regions, code.saturating_add(i*4))
            .map(|n| format!("{:08x}", n as u32)).unwrap_or_else(|| "-".to_owned())).collect();
    log_line(&format!("context candidate {address:#x}: code={code:#x} module={module:#x} version={version:?} header={}", header.join(" ")));
}
fn find_runtime_context(api: &HashLinkApi) -> Result<RuntimeContext, String> {
    if let Some(runtime) = VALIDATED_RUNTIME.get() { return Ok(*runtime); }
    let regions = collect_regions();
    let hlboot_addr = unsafe { (*(api.setup as *const HlSetup)).file_path as usize };
    let mut resolved = None;
    let mut matches = 0usize;
    if hlboot_addr != 0 && is_range_readable(&regions, hlboot_addr, 2) {
        log_line(&format!("using hl_setup.file_path {hlboot_addr:#x}"));
        scan_runtime_words(&regions, hlboot_addr, |address| {
            matches += 1;
            if matches <= 16 { describe_runtime_candidate(&regions, address); }
            resolved = validate_runtime_context(&regions, address);
            resolved.is_some()
        });
    }
    // In the new runtime the bootstrap's file pointer is not guaranteed
    // to sit beside code/module. Find the exact uploaded HLB7 header,
    // then look for the module's back-reference to the validated code.
    if resolved.is_none() {
        log_line(&format!("main_context lookup failed ({matches} candidates); trying exact Fardensa header"));
        // Try each observed runtime header, newest build first.
        'profiles: for profile in HLB7_BUILDS.iter().rev() {
            for &file_size in profile.file_sizes {
                let header_word = 7usize | ((file_size as usize) << 32);
                let mut codes = Vec::new();
                scan_runtime_words(&regions, header_word, |address| {
                    if is_range_readable(&regions,address,24) {
                        let id = unsafe { slice::from_raw_parts((address+8) as *const u8,16) };
                        if id == &profile.build_id[..] {
                            let metadata_ok = CodeMetadata::read(&regions,address).is_some();
                            let header: Vec<String> = (0..52).map(|i|
                                read_i32_if_readable(&regions,address+i*4)
                                    .map(|n| format!("{:08x}", n as u32)).unwrap_or_else(|| "-".to_owned())).collect();
                            log_line(&format!("Fardensa code header at {address:#x} metadata_valid={metadata_ok} words={}", header.join(" ")));
                            if metadata_ok { codes.push(address); }
                        }
                    }
                    codes.len() >= 4
                });
                for code in codes {
                    scan_runtime_words(&regions, code, |module| {
                        resolved = validate_code_module(&regions, 0, code, module);
                        resolved.is_some()
                    });
                    if resolved.is_some() { break 'profiles; }
                }
            }
        }
    }
    if let Some(runtime) = resolved {
        let _ = VALIDATED_RUNTIME.set(runtime);
        return Ok(runtime);
    }
    Err(format!("could not resolve validated HashLink context (file pointer candidates={matches}; Fardensa header fallback attempted)"))
}
fn validate_runtime_context(regions: &[MemoryRegion], main_context: usize) -> Option<RuntimeContext> {
    let code = read_usize_if_readable(regions, main_context.checked_add(MAIN_CONTEXT_CODE_OFFSET)?)?;
    let module = read_usize_if_readable(regions, main_context.checked_add(MAIN_CONTEXT_MODULE_OFFSET)?)?;
    validate_code_module(regions, main_context, code, module)
}
fn validate_code_module(regions: &[MemoryRegion], main_context: usize, code: usize, module: usize) -> Option<RuntimeContext> {
    if code == 0 || module == 0 || read_usize_if_readable(regions,module)? != code { return None; }
    let metadata = CodeMetadata::read(regions,code)?;
    let table_len = metadata.nfunctions.checked_add(metadata.nnatives)?;
    let ptrs = read_usize_if_readable(regions,module.checked_add(HL_MODULE_FUNCTIONS_PTRS_OFFSET)?)?;
    let indices = read_usize_if_readable(regions,module.checked_add(HL_MODULE_FUNCTIONS_INDEXES_OFFSET)?)?;
    if !is_range_readable(regions,ptrs,table_len.checked_mul(size_of::<usize>())?)
        || !is_range_readable(regions,indices,table_len.checked_mul(size_of::<i32>())?) { return None; }
    let runtime = RuntimeContext {main_context,code,module};
    // A matching memory word alone is never sufficient: resolve the
    // expected Game.update through typed metadata before accepting.
    let site = find_method_site_from_metadata(&runtime,"Game","update")?;
    if metadata.version == 7 {
        let fi = hlb7_profile(metadata.nfunctions)?.game_update;
        if fi >= table_len || read_usize_if_readable(regions,ptrs.checked_add(fi*size_of::<usize>())?)? != site.start { return None; }
    }
    NEW_HASHLINK_RUNTIME.store(metadata.version == 7, Ordering::Release);
    log_line(&format!("validated HashLink bytecode version {} ({} functions), module={module:#x}", metadata.version,metadata.nfunctions));
    Some(runtime)
}

fn read_usize_if_readable(regions: &[MemoryRegion], address: usize) -> Option<usize> {
    if !is_range_readable(regions, address, size_of::<usize>()) {
        return None;
    }
    Some(unsafe { std::ptr::read_unaligned(address as *const usize) })
}

fn read_i32_if_readable(regions: &[MemoryRegion], address: usize) -> Option<i32> {
    if !is_range_readable(regions, address, size_of::<i32>()) {
        return None;
    }
    Some(unsafe { std::ptr::read_unaligned(address as *const i32) })
}

fn is_range_readable(regions: &[MemoryRegion], address: usize, len: usize) -> bool {
    let end = address.checked_add(len).unwrap_or(usize::MAX);
    regions.iter().any(|region| {
        region.readable && address >= region.base && end <= region.base.saturating_add(region.size)
    })
}

fn read_utf16_prefix(address: usize, max_units: usize) -> String {
    let mut units = Vec::new();
    for index in 0..max_units {
        let unit = unsafe { *((address + index * size_of::<u16>()) as *const u16) };
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    String::from_utf16_lossy(&units)
}

fn read_utf16_ptr(ptr: *const u16, max_units: usize) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut units = Vec::new();
    for index in 0..max_units {
        let unit = unsafe { *ptr.add(index) };
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    Some(String::from_utf16_lossy(&units))
}

fn resolve_hashlink() -> Result<&'static HashLinkApi, String> {
    if let Some(api) = HASHLINK.get() {
        return Ok(api);
    }

    let api = unsafe {
        let module = GetModuleHandleW(wide_nul("libhl.dll").as_ptr());
        if module.is_null() {
            return Err("libhl.dll is not loaded".to_string());
        }
        let setup = GetProcAddress(module, c"hl_setup".as_ptr() as *const u8)
            .ok_or_else(|| "missing libhl export hl_setup".to_string())?
            as *const HlSetup;
        if setup.is_null() || (*setup).resolve_symbol.is_none() {
            return Err("hl_setup.resolve_symbol is not initialized".to_string());
        }

        HashLinkApi {
            hash_utf8: load_export(module, b"hl_hash_utf8\0")?,
            dyn_geti: load_export(module, b"hl_dyn_geti\0")?,
            dyn_getp: load_export(module, b"hl_dyn_getp\0")?,
            dyn_getd: load_export(module, b"hl_dyn_getd\0")?,
            dyn_seti: load_export(module, b"hl_dyn_seti\0")?,
            dyn_setd: load_export(module, b"hl_dyn_setd\0")?,
            setup: setup as usize,
        }
    };

    let _ = HASHLINK.set(api);
    Ok(HASHLINK.get().expect("hashlink api initialized"))
}

unsafe fn load_export<T>(module: HMODULE, name: &[u8]) -> Result<T, String> {
    let ptr = GetProcAddress(module, name.as_ptr()).ok_or_else(|| {
        format!(
            "missing libhl export {}",
            String::from_utf8_lossy(&name[..name.len() - 1])
        )
    })?;
    Ok(std::mem::transmute_copy(&ptr))
}

fn resolve_symbol_string(api: &HashLinkApi, addr: *mut c_void) -> Option<String> {
    let resolve_symbol = unsafe { (*(api.setup as *const HlSetup)).resolve_symbol? };
    let mut out = [0u16; SYMBOL_BUFFER_LEN];
    let mut out_size = SYMBOL_BUFFER_LEN as i32;
    let ptr = unsafe { resolve_symbol(addr, out.as_mut_ptr(), &mut out_size) };
    if ptr.is_null() || out_size <= 0 {
        return None;
    }
    let len = out_size as usize;
    Some(String::from_utf16_lossy(&out[..len]))
}

fn hashes(api: &HashLinkApi) -> Hashes {
    *HASHES.get_or_init(|| Hashes {
        global_ui: hash(api, "globalUI"),
        world: hash(api, "world"),
        mode: hash(api, "mode"),
        prefs: hash(api, "PREFS"),
        follow_player: hash(api, "followPlayer"),
        root: hash(api, "root"),
        parent: hash(api, "parent"),
        current_window: hash(api, "currentWindow"),
        windows: hash(api, "windows"),
        length: hash(api, "length"),
        array: hash(api, "array"),
        visible: hash(api, "visible"),
        no_ui: hash(api, "noUi"),
        no_huds: hash(api, "noHuds"),
        no_unit_huds: hash(api, "noUnitHuds"),
        camp_window: hash(api, "campWindow"),
        tavern_window: hash(api, "tavernWindow"),
        rest: hash(api, "rest"),
        lock: hash(api, "lock"),
        reserve_container: hash(api, "reserveContainer"),
        tavern_inventory: hash(api, "tavernInventory"),
        tavern_cant_produce: hash(api, "tavernCantProduce"),
        leave_button: hash(api, "leaveButton"),
        content: hash(api, "content"),
        exit: hash(api, "exit"),
        focus_entry: hash(api, "focusEntry"),
        dragged_entry: hash(api, "draggedEntry"),
        hud_container: hash(api, "hudContainer"),
        assignment_hud: hash(api, "assignmentHud"),
        tool_status: hash(api, "toolStatus"),
        assignment_counter: hash(api, "assignmentCounter"),
        assignment_job: hash(api, "assignmentJob"),
        assigned_portrait: hash(api, "assignedPortrait"),
        camera_travelling: hash(api, "cameraTravelling"),
        dx: hash(api, "dx"),
        dy: hash(api, "dy"),
        zoom_travelling_speed: hash(api, "zoomTravellingSpeed"),
        pitch_travelling_speed: hash(api, "pitchTravellingSpeed"),
        rotation_travelling_speed: hash(api, "rotationTravellingSpeed"),
    })
}

fn hash(api: &HashLinkApi, name: &str) -> i32 {
    let c_name = std::ffi::CString::new(name).expect("static field hash");
    unsafe { (api.hash_utf8)(c_name.as_ptr()) }
}

fn gather_tavern_targets(api: &HashLinkApi, game: *mut VDynamic) -> Result<Vec<UiTarget>, String> {
    if game.is_null() {
        return Err("Game pointer is null".to_string());
    }

    let hashes = hashes(api);
    let mode = dyn_get_object(api, game, hashes.mode, "mode")
        .ok_or_else(|| "Game.mode is null".to_string())?;

    let mut collector = TargetCollector::new(api, hashes);
    collector.collect(mode, "mode.campWindow", hashes.camp_window, "campWindow");
    collector.collect(
        mode,
        "mode.tavernWindow",
        hashes.tavern_window,
        "tavernWindow",
    );

    if let Some(rest) = dyn_get_object(api, mode, hashes.rest, "rest") {
        collector.collect(rest, "mode.rest.lock", hashes.lock, "lock");
    }
    if let Some(camp_window) = dyn_get_object(api, mode, hashes.camp_window, "campWindow") {
        collector.collect(
            camp_window,
            "mode.campWindow.reserveContainer",
            hashes.reserve_container,
            "reserveContainer",
        );
    }
    if let Some(tavern_window) = dyn_get_object(api, mode, hashes.tavern_window, "tavernWindow") {
        collector.collect(
            tavern_window,
            "mode.tavernWindow.tavernInventory",
            hashes.tavern_inventory,
            "tavernInventory",
        );
        collector.collect(
            tavern_window,
            "mode.tavernWindow.tavernCantProduce",
            hashes.tavern_cant_produce,
            "tavernCantProduce",
        );
    }
    collector.collect_entry(dyn_get_object(api, mode, hashes.focus_entry, "focusEntry"));
    collector.collect_entry(dyn_get_object(
        api,
        mode,
        hashes.dragged_entry,
        "draggedEntry",
    ));

    let targets = collector.finish();
    if targets.is_empty() {
        return Err("no leftover UI targets were resolved".to_string());
    }
    Ok(targets)
}

fn find_dialog_window(
    api: &HashLinkApi,
    game: *mut VDynamic,
) -> Result<Option<*mut VDynamic>, String> {
    if game.is_null() {
        return Err("Game pointer is null".to_string());
    }

    let hashes = hashes(api);
    let mode = dyn_get_object(api, game, hashes.mode, "mode")
        .ok_or_else(|| "Game.mode is null".to_string())?;
    let regions = collect_regions();
    let Some(current) = dyn_get_object(api, mode, hashes.current_window, "currentWindow") else {
        return find_dialog_window_in_mode_windows(api, hashes, mode, &regions);
    };
    if is_valid_dynamic_object(&regions, current as usize)
        && resolve_visual_kind(current).is_some()
        && type_inherits_named(unsafe { (*current).t }, "ui.win.Dialog")
    {
        return Ok(Some(current));
    }
    find_dialog_window_in_mode_windows(api, hashes, mode, &regions)
}

fn find_dialog_window_in_mode_windows(
    api: &HashLinkApi,
    hashes: Hashes,
    mode: *mut VDynamic,
    regions: &[MemoryRegion],
) -> Result<Option<*mut VDynamic>, String> {
    let Some(windows) = dyn_get_object(api, mode, hashes.windows, "windows") else {
        return Ok(None);
    };
    let Some(length_type) = lookup_field_type(unsafe { (*windows).t }, hashes.length, "length")
    else {
        return Ok(None);
    };
    let Some(array_type) = lookup_field_type(unsafe { (*windows).t }, hashes.array, "array") else {
        return Ok(None);
    };

    let length = unsafe { (api.dyn_geti)(windows, hashes.length, length_type) };
    if !(1..=128).contains(&length) {
        return Ok(None);
    }

    let values_ptr =
        unsafe { (api.dyn_getp)(windows, hashes.array, array_type) } as *const *mut c_void;
    if values_ptr.is_null() {
        return Ok(None);
    }

    for index in 0..(length as usize) {
        let value = unsafe { *values_ptr.add(index) } as usize;
        if value == 0 || !is_valid_dynamic_object(regions, value) {
            continue;
        }
        let candidate = value as *mut VDynamic;
        if resolve_visual_kind(candidate).is_some()
            && type_inherits_named(unsafe { (*candidate).t }, "ui.win.Dialog")
        {
            log_line("resolved dialog window from mode.windows fallback");
            return Ok(Some(candidate));
        }
    }

    Ok(None)
}

fn find_leave_button_targets(
    api: &HashLinkApi,
    game: *mut VDynamic,
) -> Result<Vec<UiTarget>, String> {
    if game.is_null() {
        return Err("Game pointer is null".to_string());
    }

    let hashes = hashes(api);
    let mode = dyn_get_object(api, game, hashes.mode, "mode")
        .ok_or_else(|| "Game.mode is null".to_string())?;
    let regions = collect_regions();
    let mut seen = HashSet::new();
    let mut targets = Vec::new();

    if let Some(current) = dyn_get_object(api, mode, hashes.current_window, "currentWindow") {
        collect_leave_button_target(api, hashes, &regions, current, &mut seen, &mut targets);
    }

    let Some(windows) = dyn_get_object(api, mode, hashes.windows, "windows") else {
        return Ok(targets);
    };
    let Some(length_type) = lookup_field_type(unsafe { (*windows).t }, hashes.length, "length")
    else {
        return Ok(targets);
    };
    let Some(array_type) = lookup_field_type(unsafe { (*windows).t }, hashes.array, "array") else {
        return Ok(targets);
    };

    let length = unsafe { (api.dyn_geti)(windows, hashes.length, length_type) };
    if !(1..=128).contains(&length) {
        return Ok(targets);
    }

    let values_ptr =
        unsafe { (api.dyn_getp)(windows, hashes.array, array_type) } as *const *mut c_void;
    if values_ptr.is_null() {
        return Ok(targets);
    }

    for index in 0..(length as usize) {
        let value = unsafe { *values_ptr.add(index) } as usize;
        if value == 0 || !is_valid_dynamic_object(&regions, value) {
            continue;
        }
        collect_leave_button_target(
            api,
            hashes,
            &regions,
            value as *mut VDynamic,
            &mut seen,
            &mut targets,
        );
    }

    Ok(targets)
}

fn find_scene_exit_targets(
    api: &HashLinkApi,
    game: *mut VDynamic,
) -> Result<Vec<UiTarget>, String> {
    if game.is_null() {
        return Err("Game pointer is null".to_string());
    }

    let hashes = hashes(api);
    let mode = dyn_get_object(api, game, hashes.mode, "mode")
        .ok_or_else(|| "Game.mode is null".to_string())?;
    let mut targets = Vec::new();
    let mut seen = HashSet::new();
    let Some(content) = dyn_get_object_loose(api, mode, hashes.content, "content") else {
        log_line("scene exit: mode.content not resolved");
        return Ok(targets);
    };
    let Some(exit_button) = dyn_get_object_loose(api, content, hashes.exit, "exit") else {
        log_line("scene exit: content.exit not resolved");
        return Ok(targets);
    };
    let Some(kind) = resolve_visual_kind(exit_button) else {
        log_line("scene exit: content.exit is not a visual object");
        return Ok(targets);
    };
    seen.insert(exit_button as usize);
    targets.push(UiTarget {
        label: "mode.content.exit",
        object: exit_button,
        kind,
    });
    if let Some(parent) = dyn_get_object_loose(api, exit_button, hashes.parent, "parent") {
        if let Some(parent_kind) = resolve_visual_kind(parent) {
            if seen.insert(parent as usize) {
                targets.push(UiTarget {
                    label: "mode.content.exit.parent",
                    object: parent,
                    kind: parent_kind,
                });
            }
        } else {
            log_line("scene exit: content.exit.parent is not a visual object");
        }
    } else {
        log_line("scene exit: content.exit.parent not resolved");
    }
    Ok(targets)
}

fn collect_leave_button_target(
    api: &HashLinkApi,
    hashes: Hashes,
    regions: &[MemoryRegion],
    owner: *mut VDynamic,
    seen: &mut HashSet<usize>,
    targets: &mut Vec<UiTarget>,
) {
    if owner.is_null() || !is_valid_dynamic_object(regions, owner as usize) {
        return;
    }
    let Some(button) = dyn_get_object(api, owner, hashes.leave_button, "leaveButton") else {
        return;
    };
    let Some(kind) = resolve_visual_kind(button) else {
        return;
    };
    let addr = button as usize;
    if seen.insert(addr) {
        targets.push(UiTarget {
            label: "window.leaveButton",
            object: button,
            kind,
        });
    }
}

impl<'a> TargetCollector<'a> {
    fn new(api: &'a HashLinkApi, hashes: Hashes) -> Self {
        Self {
            api,
            hashes,
            seen: HashSet::new(),
            targets: Vec::new(),
        }
    }

    fn collect(
        &mut self,
        owner: *mut VDynamic,
        label: &'static str,
        field_hash: i32,
        expected_name: &str,
    ) {
        if owner.is_null() {
            return;
        }
        if let Some(object) = dyn_get_object(self.api, owner, field_hash, expected_name) {
            self.push(label, object);
        }
    }

    fn collect_entry(&mut self, entry: Option<*mut VDynamic>) {
        let Some(entry) = entry else {
            return;
        };

        self.collect(
            entry,
            "mode.entry.hudContainer",
            self.hashes.hud_container,
            "hudContainer",
        );
        self.collect(
            entry,
            "mode.entry.assignmentHud",
            self.hashes.assignment_hud,
            "assignmentHud",
        );
        self.collect(
            entry,
            "mode.entry.toolStatus",
            self.hashes.tool_status,
            "toolStatus",
        );
        self.collect(
            entry,
            "mode.entry.assignmentCounter",
            self.hashes.assignment_counter,
            "assignmentCounter",
        );
        self.collect(
            entry,
            "mode.entry.assignmentJob",
            self.hashes.assignment_job,
            "assignmentJob",
        );
        self.collect(
            entry,
            "mode.entry.assignedPortrait",
            self.hashes.assigned_portrait,
            "assignedPortrait",
        );
    }

    fn push(&mut self, label: &'static str, object: *mut VDynamic) {
        let Some(kind) = resolve_visual_kind(object) else {
            return;
        };
        let addr = object as usize;
        if self.seen.insert(addr) {
            self.targets.push(UiTarget {
                label,
                object,
                kind,
            });
        }
    }

    fn finish(self) -> Vec<UiTarget> {
        self.targets
    }
}

fn dyn_get_object(
    api: &HashLinkApi,
    object: *mut VDynamic,
    field_hash: i32,
    expected_name: &str,
) -> Option<*mut VDynamic> {
    if object.is_null() {
        return None;
    }
    let field_type = lookup_field_type(unsafe { (*object).t }, field_hash, expected_name)?;
    let value = unsafe { (api.dyn_getp)(object, field_hash, field_type) };
    if value.is_null() {
        None
    } else {
        Some(value as *mut VDynamic)
    }
}

fn dyn_get_object_loose(
    api: &HashLinkApi,
    object: *mut VDynamic,
    field_hash: i32,
    expected_name: &str,
) -> Option<*mut VDynamic> {
    if object.is_null() {
        return None;
    }
    let field_type = lookup_field_type(unsafe { (*object).t }, field_hash, expected_name)
        .or_else(|| lookup_field_type_by_hash(unsafe { (*object).t }, field_hash))?;
    let value = unsafe { (api.dyn_getp)(object, field_hash, field_type) };
    if value.is_null() {
        None
    } else {
        Some(value as *mut VDynamic)
    }
}

fn resolve_visual_kind(object: *mut VDynamic) -> Option<VisualKind> {
    if object.is_null() {
        return None;
    }
    let ty = unsafe { (*object).t };
    if type_inherits_named(ty, "h2d.Object") {
        Some(VisualKind::H2d)
    } else if type_inherits_named(ty, "h3d.scene.Object") {
        Some(VisualKind::H3d)
    } else {
        None
    }
}

fn type_inherits_named(mut ty: *mut HlType, expected_name: &str) -> bool {
    while !ty.is_null() {
        let kind = unsafe { (*ty).kind };
        if kind != TYPE_KIND_OBJ && kind != TYPE_KIND_STRUCT {
            return false;
        }
        let type_obj = unsafe { (*ty).data as *mut HlTypeObj };
        if type_obj.is_null() {
            return false;
        }
        if let Some(type_name) = read_utf16_ptr(unsafe { (*type_obj).name }, 128) {
            if static_type_name_matches(&type_name, expected_name) {
                return true;
            }
        }
        ty = unsafe { (*type_obj).super_type };
    }
    false
}

fn lookup_field_type(
    mut ty: *mut HlType,
    field_hash: i32,
    expected_name: &str,
) -> Option<*mut HlType> {
    while !ty.is_null() {
        let kind = unsafe { (*ty).kind };
        if kind != TYPE_KIND_OBJ && kind != TYPE_KIND_STRUCT {
            return None;
        }
        let type_obj = unsafe { (*ty).data as *mut HlTypeObj };
        if type_obj.is_null() {
            return None;
        }
        let nfields = unsafe { (*type_obj).nfields.max(0) as usize };
        for index in 0..nfields {
            let field = unsafe { &*(*type_obj).fields.add(index) };
            if field.hashed_name == field_hash
                && read_utf16_ptr(field.name, 128).as_deref() == Some(expected_name)
            {
                return Some(field.t);
            }
        }
        ty = unsafe { (*type_obj).super_type };
    }
    None
}

fn lookup_field_type_by_hash(mut ty: *mut HlType, field_hash: i32) -> Option<*mut HlType> {
    while !ty.is_null() {
        let kind = unsafe { (*ty).kind };
        if kind != TYPE_KIND_OBJ && kind != TYPE_KIND_STRUCT {
            return None;
        }
        let type_obj = unsafe { (*ty).data as *mut HlTypeObj };
        if type_obj.is_null() {
            return None;
        }
        let nfields = unsafe { (*type_obj).nfields.max(0) as usize };
        for index in 0..nfields {
            let field = unsafe { &*(*type_obj).fields.add(index) };
            if field.hashed_name == field_hash {
                return Some(field.t);
            }
        }
        ty = unsafe { (*type_obj).super_type };
    }
    None
}

fn describe_field_names(mut ty: *mut HlType) -> String {
    let mut names = Vec::new();
    while !ty.is_null() {
        let kind = unsafe { (*ty).kind };
        if kind != TYPE_KIND_OBJ && kind != TYPE_KIND_STRUCT {
            break;
        }
        let type_obj = unsafe { (*ty).data as *mut HlTypeObj };
        if type_obj.is_null() {
            break;
        }
        let nfields = unsafe { (*type_obj).nfields.max(0) as usize };
        for index in 0..nfields {
            let field = unsafe { &*(*type_obj).fields.add(index) };
            let name = read_utf16_ptr(field.name, 128).unwrap_or_else(|| "<null>".to_string());
            names.push(format!("{}#{:x}", name, field.hashed_name));
        }
        ty = unsafe { (*type_obj).super_type };
    }
    names.join(", ")
}

fn collect_regions() -> Vec<MemoryRegion> {
    let mut regions = Vec::new();
    let mut addr = 0usize;
    let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };

    while unsafe {
        VirtualQuery(
            addr as *const c_void,
            &mut mbi,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    } == size_of::<MEMORY_BASIC_INFORMATION>()
    {
        if mbi.RegionSize == 0 {
            break;
        }
        let protect = mbi.Protect;
        let readable = mbi.State == MEM_COMMIT
            && (protect & PAGE_GUARD == 0)
            && (protect & PAGE_NOACCESS == 0)
            && matches!(
                protect & 0xFF,
                PAGE_READONLY
                    | PAGE_READWRITE
                    | PAGE_WRITECOPY
                    | PAGE_EXECUTE_READ
                    | PAGE_EXECUTE_READWRITE
            );
        let writable = mbi.State == MEM_COMMIT
            && (protect & PAGE_GUARD == 0)
            && (protect & PAGE_NOACCESS == 0)
            && matches!(
                protect & 0xFF,
                PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE
            );
        regions.push(MemoryRegion {
            base: mbi.BaseAddress as usize,
            size: mbi.RegionSize,
            readable,
            writable,
        });
        addr = mbi.BaseAddress as usize + mbi.RegionSize;
        if addr == 0 {
            break;
        }
    }

    regions
}

fn log_line(message: &str) {
    let file = LOGGER.get_or_init(init_log_file);
    if let Ok(mut file) = file.lock() {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|dur| dur.as_secs())
            .unwrap_or(0);
        let _ = writeln!(file, "[{seconds}] {message}");
    }
}

fn now_millis() -> isize {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|dur| dur.as_millis().min(isize::MAX as u128) as isize)
        .unwrap_or(0)
}

fn init_log_file() -> Mutex<std::fs::File> {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap_or_else(|_| {
            let fallback = std::env::temp_dir().join("wartales_hideui.log");
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(fallback)
                .expect("fallback log file")
        });
    Mutex::new(file)
}

fn log_path() -> PathBuf {
    let instance = DLL_INSTANCE.load(Ordering::Relaxed) as HINSTANCE;
    if instance.is_null() {
        return std::env::temp_dir().join("wartales_hideui.log");
    }

    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(instance, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 {
        return std::env::temp_dir().join("wartales_hideui.log");
    }

    let dll_path = PathBuf::from(OsString::from_wide(&buf[..len]));
    let base = tool_root_from_binary(&dll_path).unwrap_or_else(|| {
        dll_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir)
    });
    base.join("logs").join("wartales_hideui.log")
}

fn tool_root_from_binary(path: &Path) -> Option<PathBuf> {
    let release = path.parent()?;
    let target = release.parent()?;
    if !release
        .file_name()?
        .to_string_lossy()
        .eq_ignore_ascii_case("release")
    {
        return None;
    }
    if !target
        .file_name()?
        .to_string_lossy()
        .to_ascii_lowercase()
        .starts_with("target")
    {
        return None;
    }
    target.parent().map(Path::to_path_buf)
}

fn resolve_hotkey_config() -> Result<wartales_hideui_config::HotkeyConfig, String> {
    let instance = DLL_INSTANCE.load(Ordering::Relaxed) as HINSTANCE;
    let binary_dir = binary_dir_from_module(instance)
        .ok_or_else(|| "Could not resolve runtime DLL directory".to_string())?;
    load_config(&binary_dir)
}

fn binary_dir_from_module(instance: HINSTANCE) -> Option<PathBuf> {
    if instance.is_null() {
        return None;
    }

    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(instance, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 {
        return None;
    }

    PathBuf::from(OsString::from_wide(&buf[..len]))
        .parent()
        .map(Path::to_path_buf)
}

fn wide_nul(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(iter::once(0)).collect()
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}


// Experimental camera snapshot and title-screen support.
const CAMERA_RESET_FIELDS: &[(&str, &[&str])] = &[
    ("", &["adminZoom", "mouseZoom", "targetMouseZoom", "cameraZ"]),
    ("cameraAngle", &["x", "y", "zoom"]),
    ("cameraTarget", &["x", "y", "z"]),
    ("cameraPos2DTarget", &["x", "y"]),
    ("view", &["ax", "ay", "x", "y", "z"]),
];
struct CameraResetSnapshot {
    world: usize,
    mode: usize,
    values: Vec<f64>,
}
thread_local! {
    static CAMERA_RESET: std::cell::RefCell<Option<CameraResetSnapshot>> = const { std::cell::RefCell::new(None) };
    static TITLE_VISIBILITY: Cell<Option<(usize, usize, i32)>> = const { Cell::new(None) };
    static TITLE_LAST_TOGGLE: Cell<usize> = const { Cell::new(0) };
    static PITCH_OVERRIDE_WORLD: Cell<usize> = const { Cell::new(0) };
    static PITCH_LIMIT_REPORTED: Cell<bool> = const { Cell::new(false) };
}
static ORIGINAL_TITLE_UPDATE: AtomicIsize = AtomicIsize::new(0);
static TITLE_TOGGLE_GENERATION: AtomicUsize = AtomicUsize::new(0);
static TITLE_HOOK_SEEN: AtomicBool = AtomicBool::new(false);
fn clear_camera_reset_snapshot() {
    CAMERA_RESET.with(|state| { state.borrow_mut().take(); });
    PITCH_OVERRIDE_WORLD.with(|state| state.set(0));
}
fn camera_reset_mode(api: &HashLinkApi, game: *mut VDynamic) -> usize {
    dyn_get_object(api, game, hash(api, "mode"), "mode").map_or(0, |p| p as usize)
}
fn camera_reset_slots(api: &HashLinkApi, world: *mut VDynamic) -> Option<Vec<(*mut VDynamic, i32)>> {
    let mut slots = Vec::new();
    for &(group, fields) in CAMERA_RESET_FIELDS {
        let owner = if group.is_empty() {
            world
        } else {
            let object = dyn_get_object_loose(api, world, hash(api, group), group)?;
            if unsafe { (*(*object).t).kind } != 15 { return None; }
            object
        };
        for &field in fields {
            let key = hash(api, field);
            if group.is_empty() {
                let ty = lookup_field_type(unsafe { (*owner).t }, key, field)?;
                if unsafe { (*ty).kind } != 6 { return None; }
            }
            slots.push((owner, key));
        }
    }
    Some(slots)
}
fn capture_camera_reset_snapshot(api: &HashLinkApi, game: *mut VDynamic, world: *mut VDynamic) {
    let mode = camera_reset_mode(api, game);
    CAMERA_RESET.with(|state| {
        let mut state = state.borrow_mut();
        if state.as_ref().is_some_and(|s| s.world == world as usize && s.mode == mode) { return; }
        *state = None;
        PITCH_OVERRIDE_WORLD.with(|pitch| pitch.set(0));
        let Some(slots) = camera_reset_slots(api, world) else { return; };
        let values: Vec<f64> = slots.iter().map(|&(object, key)| unsafe { (api.dyn_getd)(object, key) }).collect();
        if !values.iter().all(|v| v.is_finite()) { return; }
        *state = Some(CameraResetSnapshot { world: world as usize, mode, values });
        log_line("Num5 camera snapshot captured");
    });
}
fn restore_camera_reset_snapshot(api: &HashLinkApi, game: *mut VDynamic, world: *mut VDynamic) {
    let mode = camera_reset_mode(api, game);
    CAMERA_RESET.with(|state| {
        let state = state.borrow();
        let Some(s) = state.as_ref() else { log_line("Num5: no camera snapshot"); return; };
        if s.world != world as usize || s.mode != mode { return; }
        let Some(slots) = camera_reset_slots(api, world) else { log_line("Num5: camera fields unavailable"); return; };
        if slots.len() != s.values.len() { return; }
        for ((object, key), value) in slots.into_iter().zip(s.values.iter().copied()) {
            write_number_field(api, object, key, value);
        }
        log_line("Num5 camera snapshot restored");
    });
}
fn ensure_title_update_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_TITLE_UPDATE.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "ui.win.TitleScreen", "update")
        .ok_or_else(|| "could not locate ui.win.TitleScreen.update".to_string())?;
    let trampoline = install_detour(site.start, title_update_detour as *const c_void)?;
    ORIGINAL_TITLE_UPDATE.store(trampoline as isize, Ordering::Release);
    log_line("installed TitleScreen.update detour");
    Ok(())
}
fn title_visual(api: &HashLinkApi, title: *mut VDynamic) -> Option<*mut VDynamic> {
    let get = |o, n: &str| dyn_get_object(api, o, hash(api, n), n);
    // TitleScreen owns a separate two-dimensional window. Prefer the whole
    // window (logos, buttons, labels), not the animated 3D background.
    let win = get(title, "win")?;
    if type_inherits_named(unsafe { (*win).t }, "h2d.Object") { return Some(win); }
    let root = get(win, "root").or_else(|| get(win, "mainMenu"))?;
    if type_inherits_named(unsafe { (*root).t }, "h2d.Object") { Some(root) } else { None }
}
unsafe extern "system" fn title_update_detour(title: *mut VDynamic, dt: f64) {
    let address = ORIGINAL_TITLE_UPDATE.load(Ordering::Acquire);
    if address == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(address) };
    unsafe { original(title, dt); }
    if !TITLE_HOOK_SEEN.swap(true, Ordering::Relaxed) {
        log_line("TitleScreen.update detour entered");
    }
    let generation = TITLE_TOGGLE_GENERATION.load(Ordering::Acquire);
    let requested = TITLE_LAST_TOGGLE.with(|last| last.get() != generation);
    let Ok(api) = resolve_hashlink() else { return; };
    if title.is_null() || !type_inherits_named(unsafe { (*title).t }, "ui.win.TitleScreen") { return; }
    let Some(root) = title_visual(api, title) else {
        if requested {
            TITLE_LAST_TOGGLE.with(|last| last.set(generation));
            PENDING_TOGGLE.store(false, Ordering::Release);
            log_line("TitleScreen: UI root unavailable");
            log_line(&format!("TitleScreen fields: {}", describe_field_names(unsafe { (*title).t })));
        }
        return;
    };
    let visible = hash(api, "visible");
    let Some(ty) = lookup_field_type(unsafe { (*root).t }, visible, "visible") else {
        if requested {
            TITLE_LAST_TOGGLE.with(|last| last.set(generation));
            PENDING_TOGGLE.store(false, Ordering::Release);
            log_line("TitleScreen: visible field unavailable");
        }
        return;
    };
    let Ok(set_visible) = resolve_object_set_visible(api) else { return; };
    let current = unsafe { (api.dyn_geti)(root, visible, ty) };
    TITLE_VISIBILITY.with(|state| {
        let saved = state.get().filter(|&(t, r, _)| t == title as usize && r == root as usize);
        state.set(saved);
        if requested {
            TITLE_LAST_TOGGLE.with(|last| last.set(generation));
            PENDING_TOGGLE.store(false, Ordering::Release);
            if let Some((_, _, previous)) = saved {
                unsafe { set_visible(root, previous); }
                state.set(None);
                log_line("TitleScreen UI restored");
            } else {
                state.set(Some((title as usize, root as usize, current)));
                unsafe { set_visible(root, 0); }
                log_line("TitleScreen UI hidden");
            }
        } else if saved.is_some() && current != 0 {
            unsafe { set_visible(root, 0); }
        }
    });
}


// Extend the pitch range only for HideUI's explicitly activated camera control.
// world.World.updateInputsCamera clamps cameraAngle.y to +/-0.1 in the
// non-admin game. updateCamera applies travel after that call and interpolates
// view.ay. Preserve the pre-clamp value rather than changing global admin flags.
const EXTENDED_PITCH_LIMIT: f64 = std::f64::consts::FRAC_PI_2;
static ORIGINAL_PITCH_INPUT: AtomicIsize = AtomicIsize::new(0);

fn ensure_pitch_input_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_PITCH_INPUT.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "world.World", "updateInputsCamera")
        .ok_or_else(|| "could not locate world.World.updateInputsCamera".to_string())?;
    let trampoline = install_detour(site.start, pitch_input_detour as *const c_void)?;
    ORIGINAL_PITCH_INPUT.store(trampoline as isize, Ordering::Release);
    log_line("installed World.updateInputsCamera extended pitch detour");
    Ok(())
}

fn pitch_angle_object(api: &HashLinkApi, world: *mut VDynamic) -> Option<*mut VDynamic> {
    let angle = dyn_get_object_loose(api, world, hash(api, "cameraAngle"), "cameraAngle")?;
    if unsafe { (*(*angle).t).kind } != 15 { return None; }
    Some(angle)
}

unsafe extern "system" fn pitch_input_detour(world: *mut VDynamic, dt: f64) {
    let address = ORIGINAL_PITCH_INPUT.load(Ordering::Acquire);
    if address == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(address) };
    let active = !world.is_null()
        && hidden_active()
        && REQUESTED_HIDDEN.load(Ordering::Relaxed)
        && PITCH_OVERRIDE_WORLD.with(|state| state.get() == world as usize);
    if !active {
        unsafe { original(world, dt); }
        return;
    }
    let Ok(api) = resolve_hashlink() else {
        unsafe { original(world, dt); }
        return;
    };
    let Some(angle) = pitch_angle_object(api, world) else {
        unsafe { original(world, dt); }
        return;
    };
    let y = hash(api, "y");
    let before = unsafe { (api.dyn_getd)(angle, y) };
    unsafe { original(world, dt); }
    // Resolve the live field again after the game's function returns.
    let Some(angle) = pitch_angle_object(api, world) else { return; };
    let after = unsafe { (api.dyn_getd)(angle, y) };
    if !before.is_finite() || !after.is_finite() { return; }

    // Restore only if the normal clamp has erased an extended pitch.
    // Other input is preserved while inside the ordinary range.
    let restored = if before.abs() > 0.100001 && after.abs() <= 0.100001 {
        if !PITCH_LIMIT_REPORTED.with(|state| state.replace(true)) {
            log_line(&format!("extended pitch bypassed vanilla clamp: {before} -> {after}"));
        }
        before
    } else {
        after
    };
    let bounded = restored.clamp(-EXTENDED_PITCH_LIMIT, EXTENDED_PITCH_LIMIT);
    let speed_key = hashes(api).pitch_travelling_speed;
    let speed = unsafe { (api.dyn_getd)(world, speed_key) };
    // updateCamera adds speed*0.1*dt after this hook. Bound the
    // next step too, and stop outward movement at the extended endpoint.
    if speed.is_finite() && dt.is_finite() && dt > 0.0 {
        let next = bounded + speed * 0.1 * dt;
        if next > EXTENDED_PITCH_LIMIT && speed > 0.0 {
            write_number_field(api, world, speed_key, ((EXTENDED_PITCH_LIMIT - bounded) / (0.1 * dt)).max(0.0));
        } else if next < -EXTENDED_PITCH_LIMIT && speed < 0.0 {
            write_number_field(api, world, speed_key, ((-EXTENDED_PITCH_LIMIT - bounded) / (0.1 * dt)).min(0.0));
        }
    }
    if bounded != after {
        write_number_field(api, angle, y, bounded);
    }
}

fn stop_extended_pitch_on_exit(game: *mut VDynamic) {
    let address = PITCH_OVERRIDE_WORLD.with(|state| state.replace(0));
    if address == 0 { return; }
    let Ok(api) = resolve_hashlink() else { return; };
    let h = hashes(api);
    let Some(world) = resolve_world_object(api, game, h) else { return; };
    if world as usize == address {
        write_number_field(api, world, h.pitch_travelling_speed, 0.0);
    }
}


// Vertical translation in world coordinates, independent of pitch and zoom.
// Both camera vectors are shifted by the same Z offset after the normal
// world camera update. Remove our last offset before the next game update
// to avoid feeding it back into the game's smoothing and terrain calculations.
const CAMERA_HEIGHT_LIMIT: f64 = 100.0;
static ORIGINAL_HEIGHT_UPDATE: AtomicIsize = AtomicIsize::new(0);
static HEIGHT_MATRIX_UPDATE: AtomicIsize = AtomicIsize::new(0);
type CameraMatrixUpdateFn = unsafe extern "system" fn(*mut VDynamic);
#[derive(Clone, Copy, Default)]
struct HeightState {
    world: usize,
    offset: f64,
    applied: Option<HeightApplied>,
}
#[derive(Clone, Copy)]
struct HeightApplied {
    pos: usize,
    target: usize,
    base_pos: f64,
    base_target: f64,
    offset: f64,
}
thread_local! {
    static CAMERA_HEIGHT_STATE: Cell<HeightState> = Cell::new(HeightState::default());
}
fn ensure_camera_height_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_HEIGHT_UPDATE.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "world.World", "updateCamera")
        .ok_or_else(|| "could not locate world.World.updateCamera".to_string())?;
    let matrix = find_method_site_from_metadata(&runtime, "h3d.Camera", "update")
        .ok_or_else(|| "could not locate h3d.Camera.update".to_string())?;
    HEIGHT_MATRIX_UPDATE.store(matrix.start as isize, Ordering::Release);
    let trampoline = install_detour(site.start, camera_height_detour as *const c_void)?;
    ORIGINAL_HEIGHT_UPDATE.store(trampoline as isize, Ordering::Release);
    log_line("installed World.updateCamera vertical translation detour");
    Ok(())
}
fn height_camera_vectors(api: &HashLinkApi, world: *mut VDynamic) -> Option<(*mut VDynamic, *mut VDynamic, *mut VDynamic, i32)> {
    if world.is_null() || !type_inherits_named(unsafe { (*world).t }, "world.World") {
        return None;
    }
    scene_camera_vectors(api, world)
}
fn scene_camera_vectors(api: &HashLinkApi, owner: *mut VDynamic) -> Option<(*mut VDynamic, *mut VDynamic, *mut VDynamic, i32)> {
    let scene = dyn_get_object(api, owner, hash(api, "s3d"), "s3d")?;
    let camera = dyn_get_object(api, scene, hash(api, "camera"), "camera")?;
    if !type_inherits_named(unsafe { (*camera).t }, "h3d.Camera") { return None; }
    let pos = dyn_get_object(api, camera, hash(api, "pos"), "pos")?;
    let target = dyn_get_object(api, camera, hash(api, "target"), "target")?;
    if pos == target { return None; }
    let key = hash(api, "z");
    for vector in [pos, target] {
        let t = lookup_field_type(unsafe { (*vector).t }, key, "z")?;
        if unsafe { (*t).kind } != 6 { return None; }
    }
    Some((camera, pos, target, key))
}
fn refresh_height_camera(camera: *mut VDynamic) {
    let addr = HEIGHT_MATRIX_UPDATE.load(Ordering::Acquire);
    if addr != 0 {
        let update: CameraMatrixUpdateFn = unsafe { std::mem::transmute(addr) };
        unsafe { update(camera); }
    }
}
fn undo_height_offset(api: &HashLinkApi, world: *mut VDynamic, applied: HeightApplied) {
    let Some((camera, pos, target, key)) = height_camera_vectors(api, world) else { return; };
    if pos as usize != applied.pos || target as usize != applied.target { return; }
    let p = unsafe { (api.dyn_getd)(pos, key) };
    let t = unsafe { (api.dyn_getd)(target, key) };
    // Only undo values which still match what we wrote. Never dereference a
    // stored address or overwrite a camera vector changed by another mode.
    let mut changed = false;
    if (p - (applied.base_pos + applied.offset)).abs() < 0.00001 {
        write_number_field(api, pos, key, applied.base_pos);
        changed = true;
    }
    if (t - (applied.base_target + applied.offset)).abs() < 0.00001 {
        write_number_field(api, target, key, applied.base_target);
        changed = true;
    }
    if changed { refresh_height_camera(camera); }
}
fn reset_camera_height(game: *mut VDynamic) {
    let state = CAMERA_HEIGHT_STATE.with(|slot| slot.replace(HeightState::default()));
    let Some(applied) = state.applied else { return; };
    let Ok(api) = resolve_hashlink() else { return; };
    let Some(world) = resolve_world_object(api, game, hashes(api)) else { return; };
    if world as usize == state.world {
        undo_height_offset(api, world, applied);
        log_line("vertical camera offset reset");
    }
}
unsafe extern "system" fn camera_height_detour(world: *mut VDynamic, dt: f64) {
    let addr = ORIGINAL_HEIGHT_UPDATE.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(addr) };
    let mut state = CAMERA_HEIGHT_STATE.with(|slot| slot.replace(HeightState::default()));
    if state.world != world as usize {
        state = HeightState { world: world as usize, ..HeightState::default() };
    }
    let Ok(api) = resolve_hashlink() else {
        CAMERA_HEIGHT_STATE.with(|slot| slot.set(state));
        unsafe { original(world, dt); }
        return;
    };
    if let Some(applied) = state.applied.take() {
        undo_height_offset(api, world, applied);
    }
    unsafe { original(world, dt); }
    if !hidden_active() || !REQUESTED_HIDDEN.load(Ordering::Relaxed) {
        return;
    }
    if BATTLE_INPUT_SCOPE.with(|s| s.get()) && ORIGINAL_BATTLE_PAN.load(Ordering::Acquire) != 0 {
        return;
    }
    let stop = key_held(VK_NUMPAD0) || key_held(VK_NUMPAD5);
    let up = !stop && key_held(VK_PAGE_UP);
    let down = !stop && key_held(VK_PAGE_DOWN);
    if up != down && dt.is_finite() && dt > 0.0 {
        let direction = if up { 1.0 } else { -1.0 };
        state.offset = (state.offset + direction * camera_translation_rate(api, world) * dt.min(0.1))
            .clamp(-CAMERA_HEIGHT_LIMIT, CAMERA_HEIGHT_LIMIT);
    }
    if state.offset != 0.0 {
        if let Some((camera, pos, target, key)) = height_camera_vectors(api, world) {
            let p = unsafe { (api.dyn_getd)(pos, key) };
            let t = unsafe { (api.dyn_getd)(target, key) };
            if p.is_finite() && t.is_finite() {
                write_number_field(api, pos, key, p + state.offset);
                write_number_field(api, target, key, t + state.offset);
                refresh_height_camera(camera);
                state.applied = Some(HeightApplied {
                    pos: pos as usize, target: target as usize,
                    base_pos: p, base_target: t, offset: state.offset,
                });
            }
        }
    }
    CAMERA_HEIGHT_STATE.with(|slot| slot.set(state));
}


// HLB7 world.PlaceView.updateCamera operates on its own virtual orbit
// controller and center, rather than world.World.updateCamera. Apply an
// independent, reversible vertical presentation offset to the actual
// scene camera. Snapshot the native indoor orbit for Num5 as well.
#[derive(Clone, Copy, Default)]
struct PlaceCameraState {
    mode: usize,
    scene_camera: usize,
    controller: usize,
    center: usize,
    room: usize,
    snapshot: Option<[f64; 9]>,
    height: f64,
    applied: Option<CampApplied>,
}
thread_local! {
    static PLACE_CAMERA_STATE: Cell<PlaceCameraState> = Cell::new(PlaceCameraState::default());
}
static PLACE_CAMERA_POSITION_FN: OnceLock<usize> = OnceLock::new();
static PLACE_HEIGHT_LOGGED: AtomicBool = AtomicBool::new(false);
static PLACE_HEIGHT_UNAVAILABLE: AtomicBool = AtomicBool::new(false);
const PLACE_ORBIT_FIELDS: [&str; 5] = ["angleX", "angleZ", "distance", "lerpAngleX", "lerpAngleZ"];
const PLACE_CENTER_FIELDS: [&str; 4] = ["x", "y", "z", "w"];

fn active_place_view(api: &HashLinkApi, game: *mut VDynamic) -> Option<*mut VDynamic> {
    let mode = tomb_obj(api, game, "mode")?;
    tomb_is_type(mode, "world.PlaceView").then_some(mode)
}
fn place_orbit_parts(api: &HashLinkApi, mode: *mut VDynamic) -> Option<(*mut VDynamic, *mut VDynamic)> {
    let controller = dyn_get_object_loose(api, mode, hash(api,"camera"), "camera")?;
    if unsafe { (*(*controller).t).kind } != 15 { return None; }
    let center = tomb_obj(api, mode, "center")?;
    if !tomb_is_type(center, "h3d.Vector4Impl") { return None; }
    for name in PLACE_CENTER_FIELDS {
        let ty = lookup_field_type(unsafe { (*center).t }, hash(api,name), name)?;
        if unsafe { (*ty).kind } != 6 { return None; }
    }
    Some((controller, center))
}
fn place_orbit_values(api: &HashLinkApi, controller: *mut VDynamic, center: *mut VDynamic) -> Option<[f64;9]> {
    let mut values = [0.0;9];
    for (i,name) in PLACE_ORBIT_FIELDS.into_iter().enumerate() {
        values[i] = unsafe { (api.dyn_getd)(controller, hash(api,name)) };
    }
    for (i,name) in PLACE_CENTER_FIELDS.into_iter().enumerate() {
        values[5+i] = unsafe { (api.dyn_getd)(center, hash(api,name)) };
    }
    values.iter().all(|v| v.is_finite()).then_some(values)
}
fn place_update_position(api: &HashLinkApi, mode: *mut VDynamic) {
    let addr = if let Some(&addr) = PLACE_CAMERA_POSITION_FN.get() { addr } else {
        let Ok(rt) = find_runtime_context(api) else { return; };
        let Some(site) = find_method_site_from_metadata(&rt, "world.PlaceView", "updateCameraPos") else { return; };
        let _ = PLACE_CAMERA_POSITION_FN.set(site.start);
        site.start
    };
    let update: unsafe extern "system" fn(*mut VDynamic) = unsafe { std::mem::transmute(addr) };
    unsafe { update(mode); }
}
fn restore_place_camera_height(game: *mut VDynamic) {
    let mut state = PLACE_CAMERA_STATE.with(Cell::get);
    let applied = state.applied.take();
    PLACE_CAMERA_STATE.with(|s| s.set(state));
    let Some(applied) = applied else { return; };
    let Ok(api) = resolve_hashlink() else { return; };
    let Some(mode) = active_place_view(api, game) else { return; };
    if mode as usize != state.mode { return; }
    let Some((camera, pos, target, key)) = scene_camera_vectors(api, mode) else { return; };
    if camera as usize != state.scene_camera || pos as usize != applied.pos || target as usize != applied.target { return; }
    // The effect only wrote Z; preserve any newly changed X/Y values.
    let mut changed = false;
    for (obj, written, base) in [(pos, applied.written_pos[2], applied.base_pos[2]),
                                 (target, applied.written_target[2], applied.base_target[2])] {
        let value = unsafe { (api.dyn_getd)(obj,key) };
        if (value-written).abs() < 0.00001 {
            write_number_field(api,obj,key,base);
            changed = true;
        }
    }
    if changed {
        if let Some(refresh) = preview_camera_update_fn(api) { unsafe { refresh(camera); } }
    }
}
fn update_place_camera(game: *mut VDynamic, dt: f64) {
    if !REQUESTED_HIDDEN.load(Ordering::Acquire) || !hidden_active() {
        PLACE_CAMERA_STATE.with(|s| s.set(PlaceCameraState::default()));
        return;
    }
    let Ok(api) = resolve_hashlink() else { return; };
    let Some(mode) = active_place_view(api, game) else {
        PLACE_CAMERA_STATE.with(|s| s.set(PlaceCameraState::default()));
        return;
    };
    if apply_place_camera(api, mode, dt).is_none() && !PLACE_HEIGHT_UNAVAILABLE.swap(true,Ordering::Relaxed) {
        log_line("PlaceView: camera height unavailable; native camera unchanged");
    }
}
fn apply_place_camera(api: &HashLinkApi, mode: *mut VDynamic, dt: f64) -> Option<()> {
    let (camera, pos, target, key) = scene_camera_vectors(api, mode)?;
    let refresh = preview_camera_update_fn(api)?;
    let parts = place_orbit_parts(api,mode);
    let (controller_id, center_id) = parts.map_or((0,0), |(c,p)| (c as usize,p as usize));
    let room = if tomb_is_type(mode,"world.Ruins") { tomb_obj(api,mode,"currentRoom").map_or(0,|p|p as usize) } else { 0 };
    let mut state = PLACE_CAMERA_STATE.with(Cell::get);
    if state.mode != mode as usize || state.scene_camera != camera as usize
        || state.controller != controller_id || state.center != center_id || state.room != room {
        state = PlaceCameraState {
            mode:mode as usize, scene_camera:camera as usize, controller:controller_id, center:center_id, room,
            snapshot:parts.and_then(|(c,p)|place_orbit_values(api,c,p)), ..PlaceCameraState::default()
        };
        if state.snapshot.is_some() { log_line("Num5: PlaceView camera snapshot captured"); }
    }
    if key_pressed(VK_NUMPAD5) && !large_preview_visible() {
        state.height = 0.0;
        if let (Some((controller,center)),Some(values)) = (parts,state.snapshot) {
            for (i,name) in PLACE_ORBIT_FIELDS.into_iter().enumerate() {
                write_number_field(api,controller,hash(api,name),values[i]);
            }
            for (i,name) in PLACE_CENTER_FIELDS.into_iter().enumerate() {
                write_number_field(api,center,hash(api,name),values[5+i]);
            }
            // Native method rebuilds pos/target from typed orbit fields.
            place_update_position(api,mode);
            unsafe { refresh(camera); }
            log_line("Num5: PlaceView orbit and height restored");
        } else {
            log_line("Num5: PlaceView height restored; native orbit snapshot unavailable");
        }
    }
    let keys = camp_vector_keys(api,pos,target)?;
    let p = camp_read_vector(api,pos,keys);
    let t = camp_read_vector(api,target,keys);
    if !p.iter().chain(t.iter()).all(|v|v.is_finite()) { return None; }
    let distance = p.into_iter().zip(t).map(|(a,b)|(a-b)*(a-b)).sum::<f64>().sqrt();
    if !large_preview_visible() && !key_held(VK_NUMPAD0) && !key_held(VK_NUMPAD5)
        && distance.is_finite() && distance > 0.001 && dt.is_finite() && dt > 0.0 {
        let z = held_axis(VK_PAGE_UP,VK_PAGE_DOWN);
        if z != 0.0 {
            let rate = (distance * CAMERA_ANGULAR_RATE).clamp(0.05,40.0);
            state.height = (state.height + z*rate*dt.min(0.1)).clamp(-CAMERA_HEIGHT_LIMIT,CAMERA_HEIGHT_LIMIT);
            if !PLACE_HEIGHT_LOGGED.swap(true,Ordering::Relaxed) {
                log_line("Photo Mode: PlaceView Page Up/Down vertical translation active");
            }
        }
    }
    if state.height != 0.0 {
        let written_pos = [p[0],p[1],p[2]+state.height];
        let written_target = [t[0],t[1],t[2]+state.height];
        write_number_field(api,pos,key,written_pos[2]);
        write_number_field(api,target,key,written_target[2]);
        unsafe { refresh(camera); }
        state.applied = Some(CampApplied {
            pos:pos as usize,target:target as usize,base_pos:p,base_target:t,written_pos,written_target
        });
    }
    PLACE_CAMERA_STATE.with(|s|s.set(state));
    Some(())
}

// GridGameMode.updateDrag uses currentDist only while the vanilla zoom
// travel speed is nonzero (or the game's dev freeCam is on). XY keyboard
// travel is also gated behind Main.isAdmin. Use a presentation-only
// transform after CampMode.update instead of modifying gameplay/admin flags.
static ORIGINAL_CAMP_CAMERA: AtomicIsize = AtomicIsize::new(0);
#[derive(Clone, Copy)]
struct CampApplied {
    pos: usize,
    target: usize,
    base_pos: [f64; 3],
    base_target: [f64; 3],
    written_pos: [f64; 3],
    written_target: [f64; 3],
}
#[derive(Clone, Copy)]
struct CampCameraState {
    camp: usize,
    pan: [f64; 3],
    log_zoom: f64,
    applied: Option<CampApplied>,
    zoom_base_distance: Option<f64>,
}
impl Default for CampCameraState {
    fn default() -> Self {
        Self { camp: 0, pan: [0.0; 3], log_zoom: 0.0, applied: None, zoom_base_distance: None }
    }
}
thread_local! {
    static CAMP_CAMERA: Cell<CampCameraState> = Cell::new(CampCameraState::default());
}
fn ensure_camp_camera_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_CAMP_CAMERA.load(Ordering::Acquire) != 0 { return Ok(()); }
    // The existing height hook resolves the same h3d.Camera.update method.
    // Resolve independently so the camp fix also works if the height hook failed.
    if HEIGHT_MATRIX_UPDATE.load(Ordering::Acquire) == 0 {
        let runtime = find_runtime_context(api)?;
        let matrix = find_method_site_from_metadata(&runtime, "h3d.Camera", "update")
            .ok_or_else(|| "could not locate h3d.Camera.update".to_string())?;
        HEIGHT_MATRIX_UPDATE.store(matrix.start as isize, Ordering::Release);
    }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "world.camp.CampMode", "update")
        .ok_or_else(|| "could not locate CampMode.update".to_string())?;
    let trampoline = install_detour(site.start, camp_camera_detour as *const c_void)?;
    ORIGINAL_CAMP_CAMERA.store(trampoline as isize, Ordering::Release);
    log_line("installed CampMode.update persistent camera detour");
    Ok(())
}
fn active_camp(api: &HashLinkApi, game: *mut VDynamic) -> Option<*mut VDynamic> {
    let mode = dyn_get_object(api, game, hash(api, "mode"), "mode")?;
    let ty = unsafe { (*mode).t };
    let camp = ORIGINAL_CAMP_CAMERA.load(Ordering::Acquire) != 0
        && type_inherits_named(ty, "world.camp.CampMode");
    let tavern = ORIGINAL_TAVERN_CAMERA.load(Ordering::Acquire) != 0
        && type_inherits_named(ty, "world.tavern.TavernMode");
    if camp || tavern { Some(mode) } else { None }
}
fn camp_vector_keys(api: &HashLinkApi, pos: *mut VDynamic, target: *mut VDynamic) -> Option<[i32; 3]> {
    let names = ["x", "y", "z"];
    let keys = names.map(|n| hash(api, n));
    for vector in [pos, target] {
        for (name, key) in names.into_iter().zip(keys) {
            let ty = lookup_field_type(unsafe { (*vector).t }, key, name)?;
            if unsafe { (*ty).kind } != 6 { return None; }
        }
    }
    Some(keys)
}
fn camp_read_vector(api: &HashLinkApi, object: *mut VDynamic, keys: [i32; 3]) -> [f64; 3] {
    keys.map(|key| unsafe { (api.dyn_getd)(object, key) })
}
fn camp_write_vector(api: &HashLinkApi, object: *mut VDynamic, keys: [i32; 3], values: [f64; 3]) {
    for (key, value) in keys.into_iter().zip(values) {
        write_number_field(api, object, key, value);
    }
}
fn undo_camp_camera(api: &HashLinkApi, camp: *mut VDynamic, applied: CampApplied) {
    let Some((camera, pos, target, _)) = scene_camera_vectors(api, camp) else { return; };
    if pos as usize != applied.pos || target as usize != applied.target { return; }
    let Some(keys) = camp_vector_keys(api, pos, target) else { return; };
    let p = camp_read_vector(api, pos, keys);
    let t = camp_read_vector(api, target, keys);
    let matches = |a: [f64; 3], b: [f64; 3]| a.into_iter().zip(b).all(|(x, y)| (x - y).abs() < 0.00001);
    let mut changed = false;
    if matches(p, applied.written_pos) {
        camp_write_vector(api, pos, keys, applied.base_pos);
        changed = true;
    }
    if matches(t, applied.written_target) {
        camp_write_vector(api, target, keys, applied.base_target);
        changed = true;
    }
    if changed { refresh_height_camera(camera); }
}
// HLB7 GridGameMode.update (60762) subtracts 0.1 * the world's
// zoomTravellingSpeed from currentDist. updateDrag (60769) uses that
// distance only when zoomTravellingSpeed != 0 or the vanilla freeCam
// preference is set. Otherwise it uses a fixed tuning constant.
// Supply the desired distance and a nonzero, numerically negligible
// speed only while this grid camera is being updated. Restore all
// controller fields immediately afterwards; no admin or freeCam flags.
struct GridZoomScope {
    api: &'static HashLinkApi,
    mode: *mut VDynamic,
    world: *mut VDynamic,
    current_key: i32,
    target_key: i32,
    speed_key: i32,
    old_current: f64,
    old_target: f64,
    old_speed: f64,
}
impl Drop for GridZoomScope {
    fn drop(&mut self) {
        write_number_field(self.api,self.mode,self.current_key,self.old_current);
        write_number_field(self.api,self.mode,self.target_key,self.old_target);
        write_number_field(self.api,self.world,self.speed_key,self.old_speed);
    }
}
fn grid_zoom_float_key(api: &HashLinkApi, owner: *mut VDynamic, name: &str) -> Option<i32> {
    let key = hash(api,name);
    let ty = lookup_field_type(unsafe { (*owner).t },key,name)?;
    if unsafe { (*ty).kind } != 6 { return None; }
    Some(key)
}
static GRID_ZOOM_FAILED: AtomicBool = AtomicBool::new(false);
static GRID_ZOOM_CAMP_LOGGED: AtomicBool = AtomicBool::new(false);
static GRID_ZOOM_TAVERN_LOGGED: AtomicBool = AtomicBool::new(false);
fn grid_zoom_scope(api: &'static HashLinkApi, mode: *mut VDynamic, state: &mut CampCameraState, dt: f64) -> Option<GridZoomScope> {
    if !hidden_active() || !REQUESTED_HIDDEN.load(Ordering::Relaxed) || key_held(VK_NUMPAD5) { return None; }
    let zoom = if key_held(VK_NUMPAD0) { 0.0 } else { held_axis(VK_NUMPAD_ADD,VK_NUMPAD_SUBTRACT) };
    if zoom == 0.0 && state.zoom_base_distance.is_none() { return None; }
    let game = dyn_get_object(api,mode,hash(api,"game"),"game")?;
    let world = dyn_get_object(api,game,hash(api,"world"),"world")?;
    if !type_inherits_named(unsafe { (*world).t },"world.World") { return None; }
    let current_key = grid_zoom_float_key(api,mode,"currentDist")?;
    let target_key = grid_zoom_float_key(api,mode,"targetDist")?;
    let speed_key = grid_zoom_float_key(api,world,"zoomTravellingSpeed")?;
    let old_current = unsafe { (api.dyn_getd)(mode,current_key) };
    let old_target = unsafe { (api.dyn_getd)(mode,target_key) };
    let old_speed = unsafe { (api.dyn_getd)(world,speed_key) };
    if ![old_current,old_target,old_speed].iter().all(|v| v.is_finite()) { return None; }
    let base = if let Some(base) = state.zoom_base_distance { base } else {
        let (_,pos,target,_) = scene_camera_vectors(api,mode)?;
        let keys = camp_vector_keys(api,pos,target)?;
        let p = camp_read_vector(api,pos,keys);
        let t = camp_read_vector(api,target,keys);
        let base = p.into_iter().zip(t).map(|(p,t)| (p-t)*(p-t)).sum::<f64>().sqrt();
        if !base.is_finite() || !(0.1..=10000.0).contains(&base) { return None; }
        state.zoom_base_distance = Some(base);
        base
    };
    if dt.is_finite() && dt > 0.0 {
        state.log_zoom = (state.log_zoom - zoom*CAMERA_ANGULAR_RATE*dt.min(0.1))
            .clamp(-2.302585092994046,1.6094379124341003);
    }
    let distance = (base*state.log_zoom.exp()).clamp(0.1,10000.0);
    let scope = GridZoomScope { api,mode,world,current_key,target_key,speed_key,old_current,old_target,old_speed };
    write_number_field(api,mode,current_key,distance);
    write_number_field(api,mode,target_key,distance);
    write_number_field(api,world,speed_key,f64::EPSILON);
    let tavern = type_inherits_named(unsafe { (*mode).t },"world.tavern.TavernMode");
    let logged = if tavern { &GRID_ZOOM_TAVERN_LOGGED } else { &GRID_ZOOM_CAMP_LOGGED };
    if !logged.swap(true,Ordering::Relaxed) {
        log_line(&format!("grid native zoom active: tavern={tavern} direction={zoom} dt={dt} base={base} distance={distance}"));
    }
    Some(scope)
}
fn reset_camp_camera(game: *mut VDynamic) {
    let state = CAMP_CAMERA.with(|slot| slot.replace(CampCameraState::default()));
    let Ok(api) = resolve_hashlink() else { return; };
    if let Some(camp) = active_camp(api, game) {
        if camp as usize == state.camp {
            if let Some(applied) = state.applied { undo_camp_camera(api, camp, applied); }
        }
    }
}
fn discard_inactive_camp_camera(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else { return; };
    let active = active_camp(api, game).map_or(0, |p| p as usize);
    CAMP_CAMERA.with(|slot| {
        if slot.get().camp != active { slot.set(CampCameraState::default()); }
    });
}
unsafe extern "system" fn camp_camera_detour(camp: *mut VDynamic, dt: f64) {
    let addr = ORIGINAL_CAMP_CAMERA.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(addr) };
    unsafe { persistent_grid_camera_update(camp, dt, original); }
}

static ORIGINAL_TAVERN_CAMERA: AtomicIsize = AtomicIsize::new(0);

fn ensure_tavern_camera_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_TAVERN_CAMERA.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    if HEIGHT_MATRIX_UPDATE.load(Ordering::Acquire) == 0 {
        let matrix = find_method_site_from_metadata(&runtime, "h3d.Camera", "update")
            .ok_or_else(|| "could not locate h3d.Camera.update".to_string())?;
        HEIGHT_MATRIX_UPDATE.store(matrix.start as isize, Ordering::Release);
    }
    // TavernMode.update directly calls GridGameMode.update. Hook the
    // larger shared method and filter strictly to TavernMode instances.
    let site = find_method_site_from_metadata(&runtime, "world.GridGameMode", "update")
        .ok_or_else(|| "could not locate GridGameMode.update".to_string())?;
    let trampoline = install_detour(site.start, tavern_camera_detour as *const c_void)?;
    ORIGINAL_TAVERN_CAMERA.store(trampoline as isize, Ordering::Release);
    log_line("installed GridGameMode.update tavern camera detour");
    Ok(())
}
unsafe extern "system" fn tavern_camera_detour(mode: *mut VDynamic, dt: f64) {
    let addr = ORIGINAL_TAVERN_CAMERA.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(addr) };
    if mode.is_null() || !type_inherits_named(unsafe { (*mode).t }, "world.tavern.TavernMode") {
        unsafe { original(mode, dt); }
        return;
    }
    unsafe { persistent_grid_camera_update(mode, dt, original); }
}
// Invert the projection of the two WORLD GROUND axes onto the
// actual camera view plane. Do not mix height with the numpad axes.
static CAMP_SCREEN_BASIS_LOGGED: AtomicBool = AtomicBool::new(false);
static CAMP_SCREEN_BASIS_FAILED: AtomicBool = AtomicBool::new(false);
fn camp_ground_axes(api: &HashLinkApi, camera: *mut VDynamic, delta: [f64; 3]) -> Option<([f64; 2], [f64; 2])> {
    let matrix = dyn_get_object(api, camera, hash(api, "mcam"), "mcam")?;
    let names = ["_11", "_21", "_12", "_22"];
    let mut m = [0.0; 4];
    for (i, name) in names.into_iter().enumerate() {
        let key = hash(api, name);
        let ty = lookup_field_type(unsafe { (*matrix).t }, key, name)?;
        if unsafe { (*ty).kind } != 6 { return None; }
        m[i] = unsafe { (api.dyn_getd)(matrix, key) };
    }
    if !m.iter().all(|v| v.is_finite()) { return None; }
    let [rx, ry, ux, uy] = m;
    let det = rx * uy - ry * ux;
    let normalize = |a: [f64; 2]| -> Option<[f64; 2]> {
        let len = a[0].hypot(a[1]);
        if !len.is_finite() || len < 1e-8 { return None; }
        Some([a[0]/len, a[1]/len])
    };
    // A horizontal view projects the ground to a line. Fall back to
    // horizontal world-relative motion there, rather than injecting Z.
    let (right, forward) = if det.abs() >= 0.02 {
        let sign = det.signum();
        (normalize([uy * sign, -ux * sign])?,
         normalize([-ry * sign, rx * sign])?)
    } else {
        let back = normalize([delta[0], delta[1]])?;
        let mut right = [-back[1], back[0]];
        if right[0]*rx + right[1]*ry < 0.0 { right = [-right[0], -right[1]]; }
        (right, [-back[0], -back[1]])
    };
    if !CAMP_SCREEN_BASIS_LOGGED.swap(true, Ordering::Relaxed) {
        log_line(&format!("Camp ground pan: mcam={m:?} det={det} right={right:?} forward={forward:?} delta={delta:?}"));
    }
    Some((right, forward))
}
unsafe fn persistent_grid_camera_update(camp: *mut VDynamic, dt: f64, original: GameUpdateFn) {
    let mut state = CAMP_CAMERA.with(|slot| slot.replace(CampCameraState::default()));
    if state.camp != camp as usize {
        state = CampCameraState { camp: camp as usize, ..CampCameraState::default() };
    }
    let Ok(api) = resolve_hashlink() else {
        CAMP_CAMERA.with(|slot| slot.set(state));
        unsafe { original(camp, dt); }
        return;
    };
    if let Some(applied) = state.applied.take() { undo_camp_camera(api, camp, applied); }
    let zoom_requested = held_axis(VK_NUMPAD_ADD,VK_NUMPAD_SUBTRACT) != 0.0;
    let zoom_scope = grid_zoom_scope(api,camp,&mut state,dt);
    if zoom_requested && hidden_active() && REQUESTED_HIDDEN.load(Ordering::Relaxed)
        && zoom_scope.is_none() && !GRID_ZOOM_FAILED.swap(true,Ordering::Relaxed) {
        log_line("grid native zoom unavailable: required typed mode/world/camera fields not resolved");
    }
    unsafe { original(camp, dt); }
    // Keep the native distance selection active through the entire
    // presentation transform, including the camera matrix refreshes.
    // The guard restores the controller fields on every return.
    if !hidden_active() || !REQUESTED_HIDDEN.load(Ordering::Relaxed) || key_held(VK_NUMPAD5) {
        return;
    }
    if camp.is_null() { return; }
    let ty = unsafe { (*camp).t };
    let tavern = type_inherits_named(ty, "world.tavern.TavernMode");
    if !tavern && !type_inherits_named(ty, "world.camp.CampMode") { return; }
    let Some((camera, pos, target, _)) = scene_camera_vectors(api, camp) else {
        CAMP_CAMERA.with(|slot| slot.set(state)); return;
    };
    let Some(keys) = camp_vector_keys(api, pos, target) else {
        CAMP_CAMERA.with(|slot| slot.set(state)); return;
    };
    let p = camp_read_vector(api, pos, keys);
    let t = camp_read_vector(api, target, keys);
    if !p.iter().chain(t.iter()).all(|v| v.is_finite()) {
        CAMP_CAMERA.with(|slot| slot.set(state)); return;
    }
    let delta = std::array::from_fn::<_, 3, _>(|i| p[i] - t[i]);
    let distance = delta.iter().map(|v| v*v).sum::<f64>().sqrt();
    if !distance.is_finite() || distance < 0.001 {
        CAMP_CAMERA.with(|slot| slot.set(state)); return;
    }
    if !key_held(VK_NUMPAD0) && dt.is_finite() && dt > 0.0 {
        let dt = dt.min(0.1);
        let x = held_axis(VK_NUMPAD6, VK_NUMPAD4);
        let y = held_axis(VK_NUMPAD2, VK_NUMPAD8);
        // Both CampMode and TavernMode use this persistent XYZ offset.
        let z = held_axis(VK_PAGE_UP, VK_PAGE_DOWN);
        if x != 0.0 || y != 0.0 || z != 0.0 {
            // Camp pan remains strictly on the world ground plane.
            // Only Page Up/Down contributes to the vertical offset.
            // Preserve the established Tavern behavior.
            let movement = if tavern {
                let az = dyn_get_object(api, camp, hash(api, "camera"), "camera")
                    .filter(|o| unsafe { (*(*(*o)).t).kind } == 15)
                    .map(|o| unsafe { (api.dyn_getd)(o, hash(api, "angleZ")) })
                    .filter(|a| a.is_finite());
                let angle = az.map(|a| a + std::f64::consts::PI)
                    .unwrap_or_else(|| delta[1].atan2(delta[0]) - std::f64::consts::FRAC_PI_2);
                let (sin, cos) = angle.sin_cos();
                [x * cos - y * sin, x * sin + y * cos, z]
            } else {
                // Rebuild mcam from the unmodified live pose after the
                // native grid update, before computing the ground axes.
                refresh_height_camera(camera);
                if let Some((right, forward)) = camp_ground_axes(api, camera, delta) {
                    let dx = x * right[0] - y * forward[0];
                    let dy = x * right[1] - y * forward[1];
                    let len = dx.hypot(dy);
                    let scale = if len > 1e-8 { (x*x+y*y).sqrt()/len } else { 0.0 };
                    [dx * scale, dy * scale, z]
                } else {
                    if (x != 0.0 || y != 0.0) && !CAMP_SCREEN_BASIS_FAILED.swap(true, Ordering::Relaxed) {
                        log_line("Camp ground pan: view matrix unavailable; leaving XY unchanged");
                    }
                    [0.0, 0.0, z]
                }
            };
            let norm = (x*x + y*y + z*z).sqrt().max(1.0);
            let rate = (distance * CAMERA_ANGULAR_RATE).clamp(0.05, 40.0) * dt / norm;
            state.pan[0] = (state.pan[0] + movement[0] * rate).clamp(-100.0, 100.0);
            state.pan[1] = (state.pan[1] + movement[1] * rate).clamp(-100.0, 100.0);
            state.pan[2] = (state.pan[2] + movement[2] * rate).clamp(-CAMERA_HEIGHT_LIMIT, CAMERA_HEIGHT_LIMIT);
        }
    }
    // Keep zoom as an absolute desired orbit radius, not as a second
    // multiplier of the native zoom. A native drag/rotation refresh may
    // have returned the pose to its default distance earlier this frame.
    // Apply the radius and the unchanged XYZ pan as one transform.
    let wanted_distance = state.zoom_base_distance
        .map(|base| (base * state.log_zoom.exp()).clamp(0.1,10000.0))
        .filter(|v| v.is_finite())
        .unwrap_or(distance);
    let scale = wanted_distance / distance;
    if state.pan != [0.0; 3] || (wanted_distance-distance).abs() > 0.00001 {
        let target_out = [t[0] + state.pan[0], t[1] + state.pan[1], t[2] + state.pan[2]];
        let pos_out = std::array::from_fn(|i| target_out[i] + delta[i]*scale);
        camp_write_vector(api, target, keys, target_out);
        camp_write_vector(api, pos, keys, pos_out);
        refresh_height_camera(camera);
        state.applied = Some(CampApplied {
            pos: pos as usize, target: target as usize,
            base_pos: p, base_target: t, written_pos: pos_out, written_target: target_out,
        });
    }
    // Only restore the temporary native controller fields once zoom
    // and translation have both been applied to the live camera.
    drop(zoom_scope);
    CAMP_CAMERA.with(|slot| slot.set(state));
}


// FiefMode.updateCamera renders the castle/quarter overview from a
// scripted currentCam. Preserve the scripted camera and add a separate
// presentation transform to the live scene camera, not to the prefab.
static ORIGINAL_FIEF_CAMERA: AtomicIsize = AtomicIsize::new(0);
#[derive(Clone, Copy, Default)]
struct FiefCameraState {
    mode: usize,
    preset: usize,
    pan: [f64; 3],
    log_zoom: f64,
    yaw: f64,
    pitch: f64,
    applied: Option<CampApplied>,
}
thread_local! {
    static FIEF_CAMERA: Cell<FiefCameraState> = Cell::new(FiefCameraState::default());
}
fn ensure_fief_camera_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_FIEF_CAMERA.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    if HEIGHT_MATRIX_UPDATE.load(Ordering::Acquire) == 0 {
        let matrix = find_method_site_from_metadata(&runtime, "h3d.Camera", "update")
            .ok_or_else(|| "could not locate h3d.Camera.update".to_string())?;
        HEIGHT_MATRIX_UPDATE.store(matrix.start as isize, Ordering::Release);
    }
    let site = find_method_site_from_metadata(&runtime, "st.player.fief.FiefMode", "updateCamera")
        .ok_or_else(|| "could not locate FiefMode.updateCamera".to_string())?;
    let trampoline = install_detour(site.start, fief_camera_detour as *const c_void)?;
    ORIGINAL_FIEF_CAMERA.store(trampoline as isize, Ordering::Release);
    log_line("installed FiefMode.updateCamera free-camera detour");
    Ok(())
}
fn active_fief(api: &HashLinkApi, game: *mut VDynamic) -> Option<*mut VDynamic> {
    let mode = dyn_get_object(api, game, hash(api, "mode"), "mode")?;
    if type_inherits_named(unsafe { (*mode).t }, "st.player.fief.FiefMode") { Some(mode) } else { None }
}
fn reset_fief_camera(game: *mut VDynamic) {
    let state = FIEF_CAMERA.with(|slot| slot.replace(FiefCameraState::default()));
    let Some(applied) = state.applied else { return; };
    let Ok(api) = resolve_hashlink() else { return; };
    if let Some(mode) = active_fief(api, game) {
        if mode as usize == state.mode { undo_camp_camera(api, mode, applied); return; }
    }
    // The Fief can share the world's scene. Restore only if the live
    // vectors still contain exactly the values written by this mod.
    if let Some(world) = resolve_world_object(api, game, hashes(api)) {
        undo_camp_camera(api, world, applied);
    }
}
fn discard_inactive_fief_camera(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else { return; };
    let active = active_fief(api, game).map_or(0, |p| p as usize);
    if FIEF_CAMERA.with(|slot| slot.get().mode != active) { reset_fief_camera(game); }
}
unsafe extern "system" fn fief_camera_detour(mode: *mut VDynamic, dt: f64) {
    let addr = ORIGINAL_FIEF_CAMERA.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(addr) };
    let mut state = FIEF_CAMERA.with(|slot| slot.replace(FiefCameraState::default()));
    if state.mode != mode as usize {
        state = FiefCameraState { mode: mode as usize, ..FiefCameraState::default() };
    }
    let Ok(api) = resolve_hashlink() else {
        FIEF_CAMERA.with(|slot| slot.set(state));
        unsafe { original(mode, dt); }
        return;
    };
    if mode.is_null() || !type_inherits_named(unsafe { (*mode).t }, "st.player.fief.FiefMode") {
        unsafe { original(mode, dt); }
        return;
    }
    if let Some(applied) = state.applied.take() { undo_camp_camera(api, mode, applied); }
    unsafe { original(mode, dt); }
    if !hidden_active() || !REQUESTED_HIDDEN.load(Ordering::Relaxed) || key_held(VK_NUMPAD5) {
        return;
    }
    let Some(preset) = dyn_get_object(api, mode, hash(api, "currentCam"), "currentCam") else { return; };
    if state.preset != preset as usize {
        state = FiefCameraState { mode: mode as usize, preset: preset as usize, ..FiefCameraState::default() };
    }
    let Some((camera, pos, target, _)) = scene_camera_vectors(api, mode) else {
        FIEF_CAMERA.with(|slot| slot.set(state)); return;
    };
    // Never edit the authored preset itself.
    if camera == preset { return; }
    let Some(keys) = camp_vector_keys(api, pos, target) else {
        FIEF_CAMERA.with(|slot| slot.set(state)); return;
    };
    let p = camp_read_vector(api, pos, keys);
    let t = camp_read_vector(api, target, keys);
    if !p.iter().chain(t.iter()).all(|v| v.is_finite()) { return; }
    let delta = std::array::from_fn::<_, 3, _>(|i| p[i] - t[i]);
    let distance = delta.iter().map(|v| v*v).sum::<f64>().sqrt();
    if !distance.is_finite() || distance < 0.001 { return; }
    let base_yaw = delta[1].atan2(delta[0]);
    let base_pitch = (delta[2] / distance).clamp(-1.0, 1.0).asin();
    if !key_held(VK_NUMPAD0) && dt.is_finite() && dt > 0.0 {
        let dt = dt.min(0.1);
        state.yaw = (state.yaw + held_axis(VK_NUMPAD1, VK_NUMPAD3) * CAMERA_ANGULAR_RATE * dt)
            .rem_euclid(std::f64::consts::TAU);
        // Keep the camera just off the poles so its up vector never
        // becomes collinear with the direction of view.
        let pole = std::f64::consts::FRAC_PI_2 - 0.001;
        let pitch = held_axis(VK_NUMPAD9, VK_NUMPAD7) * CAMERA_ANGULAR_RATE * dt;
        if pitch != 0.0 {
            state.pitch = (base_pitch + state.pitch + pitch).clamp(-pole, pole) - base_pitch;
        }
        state.log_zoom = (state.log_zoom - held_axis(VK_NUMPAD_ADD, VK_NUMPAD_SUBTRACT) * CAMERA_ANGULAR_RATE * dt)
            .clamp(-2.302585092994046, 1.6094379124341003);
        let x = held_axis(VK_NUMPAD4, VK_NUMPAD6);
        let y = held_axis(VK_NUMPAD2, VK_NUMPAD8);
        let z = held_axis(VK_PAGE_UP, VK_PAGE_DOWN);
        let (sin, cos) = (base_yaw + state.yaw).sin_cos();
        let norm = (x*x + y*y + z*z).sqrt().max(1.0);
        let rate = (distance * state.log_zoom.exp() * CAMERA_ANGULAR_RATE).clamp(0.5, 40.0) * dt / norm;
        state.pan[0] = (state.pan[0] + (x * -sin + y * cos) * rate).clamp(-1000.0, 1000.0);
        state.pan[1] = (state.pan[1] + (x * cos + y * sin) * rate).clamp(-1000.0, 1000.0);
        state.pan[2] = (state.pan[2] + z * rate).clamp(-CAMERA_HEIGHT_LIMIT, CAMERA_HEIGHT_LIMIT);
    }
    if state.log_zoom != 0.0 || state.yaw != 0.0 || state.pitch != 0.0 || state.pan != [0.0; 3] {
        let radius = distance * state.log_zoom.exp();
        let (sy, cy) = (base_yaw + state.yaw).sin_cos();
        let pole = std::f64::consts::FRAC_PI_2 - 0.001;
        let (sp, cp) = (base_pitch + state.pitch).clamp(-pole, pole).sin_cos();
        let offset = [radius * cp * cy, radius * cp * sy, radius * sp];
        let target_out = std::array::from_fn(|i| t[i] + state.pan[i]);
        let pos_out = std::array::from_fn(|i| target_out[i] + offset[i]);
        camp_write_vector(api, target, keys, target_out);
        camp_write_vector(api, pos, keys, pos_out);
        refresh_height_camera(camera);
        state.applied = Some(CampApplied {
            pos: pos as usize, target: target as usize,
            base_pos: p, base_target: t, written_pos: pos_out, written_target: target_out,
        });
    }
    FIEF_CAMERA.with(|slot| slot.set(state));
}


// Battle.updateCamera is independent of the normal world camera.
// Use a persistent visual XYZ offset after its native update. Neither
// unit selection nor gameplay position is changed by the mod.
static ORIGINAL_BATTLE_PAN: AtomicIsize = AtomicIsize::new(0);
#[derive(Clone, Copy, Default)]
struct BattlePanState {
    owner: usize,
    pan: [f64; 3],
    applied: Option<CampApplied>,
}
thread_local! {
    static BATTLE_PAN: Cell<BattlePanState> = Cell::new(BattlePanState::default());
    static BATTLE_INPUT_SCOPE: Cell<bool> = const { Cell::new(false) };
}
fn active_battle(api: &HashLinkApi, game: *mut VDynamic) -> Option<*mut VDynamic> {
    for name in ["battle", "mode"] {
        if let Some(battle) = dyn_get_object(api, game, hash(api, name), name) {
            if type_inherits_named(unsafe { (*battle).t }, "battle.Battle") {
                return Some(battle);
            }
        }
    }
    None
}
// No detour on the global Key.isPressed routine. Mask only the two
// entries which Battle.update reads, during an active hidden battle frame.
// The OS held-key sampling used by the free camera remains independent.
static BATTLE_KEY_SLOT: OnceLock<usize> = OnceLock::new();

// Resolve the keyboard object by its actual type, not a bytecode
// global index (7575 in the old build, 7837 in Fardensa).
fn resolve_battle_key_owner(api: &HashLinkApi) -> Option<*mut VDynamic> {
    let regions = collect_regions();
    let slot = if let Some(&slot) = BATTLE_KEY_SLOT.get() {
        slot
    } else {
        let runtime = find_runtime_context(api).ok()?;
        let slot = resolve_named_global_slot(&runtime, &regions, "hxd.$Key")?;
        let _ = BATTLE_KEY_SLOT.set(slot);
        log_line("battle Page keys: resolved typed hxd.$Key module global");
        slot
    };
    let value = read_usize_if_readable(&regions, slot)?;
    if !is_valid_dynamic_object(&regions, value) { return None; }
    let owner = value as *mut VDynamic;
    if !type_inherits_named(unsafe { (*owner).t }, "hxd.$Key") { return None; }
    Some(owner)
}
static BATTLE_PAGE_MASK_LOGGED: AtomicBool = AtomicBool::new(false);
static BATTLE_PAGE_UNAVAILABLE_LOGGED: AtomicBool = AtomicBool::new(false);
thread_local! {
    static BATTLE_PAGE_MASKED: Cell<bool> = const { Cell::new(false) };
}
fn battle_page_buffer(api: &HashLinkApi, owner: *mut VDynamic) -> Option<(*mut VDynamic, *mut i32)> {
    if owner.is_null() || !type_inherits_named(unsafe { (*owner).t }, "hxd.$Key") {
        return None;
    }
    let array = dyn_get_object(api, owner, hash(api, "keyPressed"), "keyPressed")?;
    let ty = unsafe { (*array).t };
    if !type_inherits_named(ty, "hl.types.ArrayBytes_Int") { return None; }
    for name in ["length", "size"] {
        let key = hash(api, name);
        let field = lookup_field_type(ty, key, name)?;
        if unsafe { (*field).kind } != 3 { return None; }
        let count = unsafe { (api.dyn_geti)(array, key, field) };
        if !(35..=65536).contains(&count) { return None; }
    }
    let key = hash(api, "bytes");
    let field = lookup_field_type(ty, key, "bytes")?;
    if unsafe { (*field).kind } != 8 { return None; }
    let data = unsafe { (api.dyn_getp)(array, key, field) } as *mut i32;
    if data.is_null() || (data as usize) % size_of::<i32>() != 0 { return None; }
    // Only the two int32 entries for PGUP=33 and PGDOWN=34.
    let start = (data as usize).checked_add(33 * size_of::<i32>())?;
    let end = start.checked_add(2 * size_of::<i32>())?;
    let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
    if unsafe { VirtualQuery(start as *const c_void, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) }
        != size_of::<MEMORY_BASIC_INFORMATION>() { return None; }
    let limit = (mbi.BaseAddress as usize).checked_add(mbi.RegionSize)?;
    if mbi.State != MEM_COMMIT || mbi.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0
        || !matches!(mbi.Protect & 0xFF, PAGE_READWRITE | PAGE_WRITECOPY)
        || start < mbi.BaseAddress as usize || end > limit { return None; }
    Some((array, start as *mut i32))
}
struct ScopedBattlePageKeys {
    api: &'static HashLinkApi,
    owner: *mut VDynamic,
    array: *mut VDynamic,
    data: *mut i32,
    original: [i32; 2],
}
impl ScopedBattlePageKeys {
    fn begin(api: &'static HashLinkApi) -> Option<Self> {
        let owner = resolve_battle_key_owner(api)?;
        let (array, data) = battle_page_buffer(api, owner)?;
        let original = unsafe { [data.read(), data.add(1).read()] };
        unsafe { data.write(0); data.add(1).write(0); }
        if !BATTLE_PAGE_MASK_LOGGED.swap(true, Ordering::Relaxed) {
            log_line("battle Page Up/Down scoped input mask active (no global key detour)");
        }
        Some(Self { api, owner, array, data, original })
    }
}
impl Drop for ScopedBattlePageKeys {
    fn drop(&mut self) {
        // Re-resolve the live array; never write into a replaced buffer.
        if let Some((array, data)) = battle_page_buffer(self.api, self.owner) {
            if array == self.array && data == self.data {
                unsafe {
                    for i in 0..2 {
                        let p = data.add(i);
                        if p.read() == 0 { p.write(self.original[i]); }
                    }
                }
            }
        }
    }
}
struct BattleInputScope {
    prev_battle: bool,
    prev_mask: bool,
    page: Option<ScopedBattlePageKeys>,
}
impl BattleInputScope {
    fn enter(game: *mut VDynamic, enabled: bool) -> Self {
        let api = if enabled { resolve_hashlink().ok() } else { None };
        let battle = api.and_then(|api| active_battle(api, game));
        let active = battle.is_some();
        let page = if ORIGINAL_BATTLE_PAN.load(Ordering::Acquire) != 0 {
            api.zip(battle).and_then(|(api, battle)| {
                scene_camera_vectors(api, battle)?;
                ScopedBattlePageKeys::begin(api)
            })
        } else { None };
        if active && page.is_none() && !BATTLE_PAGE_UNAVAILABLE_LOGGED.swap(true, Ordering::Relaxed) {
            log_line("battle Page key mask unavailable; leaving vanilla Page keys enabled");
        }
        let prev_battle = BATTLE_INPUT_SCOPE.with(|s| s.replace(active));
        let prev_mask = BATTLE_PAGE_MASKED.with(|s| s.replace(page.is_some()));
        Self { prev_battle, prev_mask, page }
    }
}
impl Drop for BattleInputScope {
    fn drop(&mut self) {
        drop(self.page.take());
        BATTLE_PAGE_MASKED.with(|s| s.set(self.prev_mask));
        BATTLE_INPUT_SCOPE.with(|s| s.set(self.prev_battle));
    }
}
fn reset_battle_pan(game: *mut VDynamic) {
    let state = BATTLE_PAN.with(|s| s.replace(BattlePanState::default()));
    let Some(applied) = state.applied else { return; };
    let Ok(api) = resolve_hashlink() else { return; };
    if let Some(battle) = active_battle(api, game) {
        if battle as usize == state.owner {
            undo_camp_camera(api, battle, applied);
            return;
        }
    }
    if let Some(world) = resolve_world_object(api, game, hashes(api)) {
        undo_camp_camera(api, world, applied);
    }
}
fn prepare_battle_pan(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else { return; };
    let active = active_battle(api, game).map_or(0, |p| p as usize);
    if key_held(VK_NUMPAD5) || BATTLE_PAN.with(|s| s.get().owner != active) {
        reset_battle_pan(game);
    }
}
fn ensure_battle_pan_detour(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_BATTLE_PAN.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    if HEIGHT_MATRIX_UPDATE.load(Ordering::Acquire) == 0 {
        let matrix = find_method_site_from_metadata(&runtime, "h3d.Camera", "update")
            .ok_or_else(|| "could not locate h3d.Camera.update".to_string())?;
        HEIGHT_MATRIX_UPDATE.store(matrix.start as isize, Ordering::Release);
    }
    let site = find_method_site_from_metadata(&runtime, "battle.Battle", "updateCamera")
        .ok_or_else(|| "could not locate Battle.updateCamera".to_string())?;
    let trampoline = install_detour(site.start, battle_pan_detour as *const c_void)?;
    ORIGINAL_BATTLE_PAN.store(trampoline as isize, Ordering::Release);
    log_line("installed Battle.updateCamera XYZ translation");
    Ok(())
}
unsafe extern "system" fn battle_pan_detour(battle: *mut VDynamic, dt: f64) {
    let addr = ORIGINAL_BATTLE_PAN.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(addr) };
    let mut state = BATTLE_PAN.with(|s| s.replace(BattlePanState::default()));
    if state.owner != battle as usize {
        state = BattlePanState { owner: battle as usize, ..BattlePanState::default() };
    }
    let Ok(api) = resolve_hashlink() else {
        BATTLE_PAN.with(|s| s.set(state));
        unsafe { original(battle, dt); }
        return;
    };
    if let Some(applied) = state.applied.take() { undo_camp_camera(api, battle, applied); }
    unsafe { original(battle, dt); }
    if !hidden_active() || !REQUESTED_HIDDEN.load(Ordering::Relaxed) || key_held(VK_NUMPAD5) { return; }
    if battle.is_null() || !type_inherits_named(unsafe { (*battle).t }, "battle.Battle") { return; }
    let Some((camera, pos, target, _)) = scene_camera_vectors(api, battle) else {
        BATTLE_PAN.with(|s| s.set(state)); return;
    };
    let Some(keys) = camp_vector_keys(api, pos, target) else {
        BATTLE_PAN.with(|s| s.set(state)); return;
    };
    let p = camp_read_vector(api, pos, keys);
    let t = camp_read_vector(api, target, keys);
    if !p.iter().chain(t.iter()).all(|v| v.is_finite()) { return; }
    let delta = std::array::from_fn::<_, 3, _>(|i| p[i] - t[i]);
    let distance = delta.iter().map(|v| v*v).sum::<f64>().sqrt();
    if !distance.is_finite() || distance < 0.001 { return; }
    if !key_held(VK_NUMPAD0) && dt.is_finite() && dt > 0.0 {
        let x = held_axis(VK_NUMPAD4, VK_NUMPAD6);
        let y = held_axis(VK_NUMPAD2, VK_NUMPAD8);
        // Fail closed: only move vertically when the vanilla Page key
        // selection has actually been suppressed for this battle frame.
        let z = if BATTLE_PAGE_MASKED.with(|s| s.get()) {
            held_axis(VK_PAGE_UP, VK_PAGE_DOWN)
        } else { 0.0 };
        let yaw = delta[1].atan2(delta[0]);
        let (sin, cos) = yaw.sin_cos();
        let norm = (x*x + y*y + z*z).sqrt().max(1.0);
        let rate = (distance * CAMERA_ANGULAR_RATE).clamp(0.5, 40.0) * dt.min(0.1) / norm;
        state.pan[0] = (state.pan[0] + (-x * sin + y * cos) * rate).clamp(-1000.0, 1000.0);
        state.pan[1] = (state.pan[1] + (x * cos + y * sin) * rate).clamp(-1000.0, 1000.0);
        state.pan[2] = (state.pan[2] + z * rate).clamp(-CAMERA_HEIGHT_LIMIT, CAMERA_HEIGHT_LIMIT);
    }
    if state.pan != [0.0; 3] {
        let pos_out = std::array::from_fn(|i| p[i] + state.pan[i]);
        let target_out = std::array::from_fn(|i| t[i] + state.pan[i]);
        camp_write_vector(api, pos, keys, pos_out);
        camp_write_vector(api, target, keys, target_out);
        refresh_height_camera(camera);
        state.applied = Some(CampApplied {
            pos: pos as usize, target: target as usize,
            base_pos: p, base_target: t, written_pos: pos_out, written_target: target_out,
        });
    }
    BATTLE_PAN.with(|s| s.set(state));
}


// Rendering-only F8 toggle. Do not write exploration flags, fog pixels,
// discovered locations or save data. Normal drawing resumes on toggle off.
static VISUAL_FOG_DISABLED: AtomicBool = AtomicBool::new(false);
static ORIGINAL_FOG_SCREEN_RENDER: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL_MAP_BITMAP_DRAW: AtomicIsize = AtomicIsize::new(0);
static FOG_SCREEN_SEEN: AtomicBool = AtomicBool::new(false);
static FOG_MAP_SEEN: AtomicBool = AtomicBool::new(false);
type FogScreenFn = unsafe extern "system" fn(*mut VDynamic);
type FogBitmapFn = unsafe extern "system" fn(*mut VDynamic, *mut VDynamic);
fn toggle_visual_fog(api: &HashLinkApi) {
    if VISUAL_FOG_DISABLED.load(Ordering::Acquire) {
        restore_tile_branch_patch();
        VISUAL_FOG_DISABLED.store(false, Ordering::Release);
        log_line("F8: normal fog drawing restored");
        return;
    }
    let screen = ensure_fog_screen_render(api);
    let map = ensure_fog_bitmap_draw(api);
    if let Err(err) = &screen { log_line(&format!("F8 world fog hook: {err}")); }
    if let Err(err) = &map { log_line(&format!("F8 map fog hook: {err}")); }
    // No MiniMap entry hooks and no writes to the persistent fowBounds.
    if map.is_ok() {
        if let Err(err) = enable_tile_branch_patch(api) {
            log_line(&format!("F8 tile loading unchanged: {err}"));
        }
    }
    if screen.is_ok() || map.is_ok() {
        FOG_SCREEN_SEEN.store(false, Ordering::Relaxed);
        FOG_MAP_SEEN.store(false, Ordering::Relaxed);
        VISUAL_FOG_DISABLED.store(true, Ordering::Release);
        log_line("F8: visual fog bypass enabled");
    } else {
        log_line("F8: no fog hooks installed; game unchanged");
    }
}
// Fardensa HLB7 MiniMap.init bytecode: the first three comparisons
// branch to the skip-tile block (1441); the fourth branches to the
// normal texture-loading block (1442). Use the JIT's opcode map rather
// than a guessed native offset. Reject any unexpected native layout.
struct TileBranchPatch {
    address: usize,
    before: Vec<u8>,
    after: Vec<u8>,
}
static TILE_BRANCH_PATCH: OnceLock<Mutex<Option<TileBranchPatch>>> = OnceLock::new();

fn prepare_tile_branch_patch(api: &HashLinkApi) -> Result<TileBranchPatch, String> {
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "ui.win.MiniMap", "init")
        .ok_or("MiniMap.init metadata not found")?;
    let regions = collect_regions();
    let code = CodeMetadata::read(&regions, runtime.code).ok_or("invalid code metadata")?;
    // CodeMetadata::read already validates the exact uploaded HLB7 build.
    if code.version != 7 { return Err("tile branch test requires the validated Fardensa build".into()); }
    let indices = read_usize_if_readable(&regions, runtime.module + HL_MODULE_FUNCTIONS_INDEXES_OFFSET)
        .ok_or("missing function indices")?;
    let fi = hlb7_profile(code.nfunctions).ok_or("unknown HLB7 profile")?.minimap_init;
    if fi >= code.nfunctions + code.nnatives { return Err("invalid MiniMap function number".into()); }
    let ptrs = read_usize_if_readable(&regions, runtime.module + HL_MODULE_FUNCTIONS_PTRS_OFFSET)
        .ok_or("missing function pointers")?;
    if read_usize_if_readable(&regions, ptrs + fi*size_of::<usize>()) != Some(site.start) {
        return Err("MiniMap function does not match named metadata".into());
    }
    let mi = read_i32_if_readable(&regions, indices + fi*4).ok_or("missing MiniMap function index")?;
    if mi < 0 || mi as usize >= code.nfunctions { return Err("invalid MiniMap metadata index".into()); }
    let f = unsafe { &*(code.functions as *const HlFunctionV7).add(mi as usize) };
    if f.findex != fi as i32 || f.nops != 2309 || f.nregs != 182 {
        return Err("unexpected MiniMap.init bytecode layout".into());
    }
    let jit = read_usize_if_readable(&regions, runtime.module + 0x30).ok_or("missing JIT base")?;
    let jit_len = read_i32_if_readable(&regions, runtime.module + 8).ok_or("missing JIT size")?;
    let debug = read_usize_if_readable(&regions, runtime.module + 0x40).ok_or("missing JIT debug table")?;
    if debug == 0 || jit == 0 || jit_len <= 0 { return Err("JIT debug offsets unavailable".into()); }
    // hl_debug_infos: offsets, vars, start, vars_size, large.
    let d = debug.checked_add((mi as usize)*32).ok_or("debug address overflow")?;
    if !is_range_readable(&regions, d, 32) { return Err("MiniMap JIT debug record unreadable".into()); }
    let offsets = read_usize_if_readable(&regions, d).ok_or("missing opcode offsets")?;
    let start = read_i32_if_readable(&regions, d+16).ok_or("missing function offset")?;
    let large = unsafe { *((d+24) as *const u8) };
    if start < 0 || large > 1 || jit.checked_add(start as usize) != Some(site.start) {
        return Err("JIT debug record does not match MiniMap entry".into());
    }
    let stride = if large == 1 { 4 } else { 2 };
    if offsets == 0 || !is_range_readable(&regions, offsets, (f.nops as usize+1)*stride) {
        return Err("opcode offset array unreadable".into());
    }
    let at = |i: usize| -> Result<usize, String> {
        let p = offsets + i*stride;
        let off = if stride == 4 { (unsafe { std::ptr::read_unaligned(p as *const u32) }) as usize }
                  else { (unsafe { std::ptr::read_unaligned(p as *const u16) }) as usize };
        if (start as usize).checked_add(off).map_or(true, |v| v >= jit_len as usize) {
            return Err("opcode outside JIT code".into());
        }
        site.start.checked_add(off).ok_or_else(|| "opcode address overflow".into())
    };
    let skip = at(1441)?;
    let load = at(1442)?;
    let loop_start = at(1412)?;
    let begin = at(1434)?;
    let end = at(1441)?;
    if !(loop_start < begin && begin < end && end <= load) || end-begin > 1024
        || !is_range_readable(&regions, begin, end-begin) {
        return Err("unexpected tile comparison range".into());
    }
    let before = unsafe { slice::from_raw_parts(begin as *const u8, end-begin) }.to_vec();
    let mut after = before.clone();
    // Log the actual map; optimized floating point comparisons can have
    // local unordered-value jumps and label/edge moves in HLB7.
    let landmarks: Vec<_> = (1412..=1414).chain(1433..=1444)
        .map(|op| at(op).map(|p| (op, p-site.start))).collect::<Result<_,_>>()?;
    log_line(&format!("F8 tile JIT opcode offsets: {landmarks:x?}"));
    let loop_end = at(1414)?;
    let load_end = at(1443)?;
    for op in [1434usize, 1436, 1438, 1440] {
        let a = at(op)?;
        let b = at(op+1)?;
        if a >= b || a < begin || b > end { return Err("invalid comparison diagnostic range".into()); }
        let mut dec = Decoder::with_ip(64, &before[a-begin..b-begin], a as u64, DecoderOptions::NONE);
        while dec.can_decode() {
            let ins = dec.decode();
            if ins.flow_control() == iced_x86::FlowControl::ConditionalBranch {
                log_line(&format!("F8 comparison {op}: {:?} +{:#x} -> +{:#x}", ins.mnemonic(), ins.ip() as usize-site.start, (ins.near_branch_target() as usize).wrapping_sub(site.start)));
            }
        }
    }
    for op in [1434usize, 1436, 1438, 1440] {
        let a = at(op)?;
        let b = at(op+1)?;
        if a < begin || b > end || a >= b || b-a > 128 {
            return Err(format!("invalid native range for tile comparison {op}"));
        }
        let bytes = &before[a-begin..b-begin];
        let mut decoder = Decoder::with_ip(64, bytes, a as u64, DecoderOptions::NONE);
        let mut found = 0;
        while decoder.can_decode() {
            let ins = decoder.decode();
            if ins.is_invalid() { return Err(format!("invalid instruction in comparison {op}")); }
            if ins.flow_control() == iced_x86::FlowControl::Next { continue; }
            if ins.flow_control() != iced_x86::FlowControl::ConditionalBranch {
                return Err(format!("unexpected control flow in comparison {op}"));
            }
            let target = ins.near_branch_target() as usize;
            let pos = ins.ip() as usize - begin;
            let len = ins.len();
            let short = len == 2 && (0x70..=0x7f).contains(&before[pos]);
            let near = len == 6 && before[pos] == 0x0f && (0x80..=0x8f).contains(&before[pos+1]);
            if !short && !near { return Err(format!("unsupported branch encoding at {op}")); }
            // The JIT emits parity checks for unordered floating point
            // operands. Leave local branches within this opcode or to
            // its successor intact; only change the tile selection edge.
            if target > ins.ip() as usize && target <= b && target < skip {
                continue;
            }
            let is_skip = (target >= loop_start && target <= loop_end)
                || (target >= skip && target < load);
            if op != 1440 {
                if !is_skip {
                    return Err(format!("tile skip target mismatch at {op}: {target:#x}"));
                }
                after[pos..pos+len].fill(0x90);
            } else if target >= load && target <= load_end {
                // Force the existing successful path, leaving the original
                // register allocation and all load/exception code intact.
                if short {
                    after[pos] = 0xeb;
                } else {
                    let rel = i32::try_from(target as i64 - (ins.ip() as i64+5))
                        .map_err(|_| "tile branch displacement out of range")?;
                    after[pos] = 0xe9;
                    after[pos+1..pos+5].copy_from_slice(&rel.to_le_bytes());
                    after[pos+5] = 0x90;
                }
            } else if is_skip && ins.next_ip() as usize == load {
                after[pos..pos+len].fill(0x90);
            } else {
                return Err(format!("tile load branch target mismatch at {op}: {target:#x}"));
            }
            found += 1;
        }
        if found != 1 { return Err(format!("expected one tile selection branch at opcode {op}, got {found}")); }
    }
    Ok(TileBranchPatch { address: begin, before, after })
}

// Change only the validated comparison bytes, on the hotkey worker.
// No detour/trampoline is inserted in the map functions. No game-state
// objects, fog bytes, or exploration bounds are written.
fn write_tile_branch_bytes(address: usize, expected: &[u8], replacement: &[u8]) -> Result<(), String> {
    if expected.is_empty() || expected.len() != replacement.len() { return Err("invalid patch length".into()); }
    let regions = collect_regions();
    if !is_range_readable(&regions,address,expected.len()) { return Err("map code unreadable".into()); }
    let suspended = suspend_other_threads()?;
    // Do not allocate or log while peers are suspended.
    let result: Result<(), &str> = (|| {
        let current = unsafe { slice::from_raw_parts(address as *const u8, expected.len()) };
        if current != expected { return Err("map code changed before patch"); }
        let mut old = 0u32;
        if unsafe { VirtualProtect(address as *const c_void, expected.len(), PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
            return Err("cannot change map code protection");
        }
        unsafe {
            copy_nonoverlapping(replacement.as_ptr(), address as *mut u8, replacement.len());
            FlushInstructionCache(GetCurrentProcess(), address as *const c_void, replacement.len());
            let mut ignored = 0u32;
            VirtualProtect(address as *const c_void, replacement.len(), old, &mut ignored);
        }
        Ok(())
    })();
    resume_threads(&suspended);
    result.map_err(str::to_owned)
}

fn enable_tile_branch_patch(api: &HashLinkApi) -> Result<(), String> {
    let mut active = TILE_BRANCH_PATCH.get_or_init(|| Mutex::new(None)).lock()
        .map_err(|_| "tile patch lock failed")?;
    if active.is_some() { return Ok(()); }
    let patch = prepare_tile_branch_patch(api)?;
    write_tile_branch_bytes(patch.address, &patch.before, &patch.after)?;
    *active = Some(patch);
    log_line("F8: validated tile comparison bypass enabled (no bounds writes)");
    Ok(())
}
fn restore_tile_branch_patch() {
    let Some(lock) = TILE_BRANCH_PATCH.get() else { return; };
    let Ok(mut active) = lock.lock() else { return; };
    let Some(patch) = active.as_ref() else { return; };
    match write_tile_branch_bytes(patch.address, &patch.after, &patch.before) {
        Ok(()) => {
            *active = None;
            log_line("F8: original tile comparisons restored; reopen map");
        }
        Err(err) => log_line(&format!("F8: could not restore tile comparisons: {err}; restart game")),
    }
}

fn ensure_fog_screen_render(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_FOG_SCREEN_RENDER.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "h3d.pass.ScreenFx", "render")
        .ok_or_else(|| "could not locate ScreenFx.render".to_string())?;
    let trampoline = install_detour(site.start, fog_screen_detour as *const c_void)?;
    ORIGINAL_FOG_SCREEN_RENDER.store(trampoline as isize, Ordering::Release);
    log_line("installed world FogOfWar render filter");
    Ok(())
}
fn ensure_fog_bitmap_draw(api: &HashLinkApi) -> Result<(), String> {
    if ORIGINAL_MAP_BITMAP_DRAW.load(Ordering::Acquire) != 0 { return Ok(()); }
    let runtime = find_runtime_context(api)?;
    let site = find_method_site_from_metadata(&runtime, "h2d.Bitmap", "draw")
        .ok_or_else(|| "could not locate Bitmap.draw".to_string())?;
    let trampoline = install_detour(site.start, fog_bitmap_detour as *const c_void)?;
    ORIGINAL_MAP_BITMAP_DRAW.store(trampoline as isize, Ordering::Release);
    log_line("installed map fog bitmap filter");
    Ok(())
}
unsafe extern "system" fn fog_screen_detour(effect: *mut VDynamic) {
    let addr = ORIGINAL_FOG_SCREEN_RENDER.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: FogScreenFn = unsafe { std::mem::transmute(addr) };
    if VISUAL_FOG_DISABLED.load(Ordering::Acquire) {
        if let Ok(api) = resolve_hashlink() {
            if let Some(shader) = dyn_get_object(api, effect, hash(api, "shader"), "shader") {
                if type_inherits_named(unsafe { (*shader).t }, "gfx.shader.FogOfWar") {
                    if !FOG_SCREEN_SEEN.swap(true, Ordering::Relaxed) {
                        log_line("F8: skipped world FogOfWar shader");
                    }
                    return;
                }
            }
        }
    }
    unsafe { original(effect); }
}
fn bitmap_has_map_fog(api: &HashLinkApi, bitmap: *mut VDynamic) -> bool {
    let mut node = dyn_get_object(api, bitmap, hash(api, "shaders"), "shaders");
    // Match only the dedicated overlay created in MiniMap.init.
    for _ in 0..64 {
        let Some(list) = node else { break; };
        if !type_inherits_named(unsafe { (*list).t }, "hxsl.ShaderList") { break; }
        if let Some(shader) = dyn_get_object(api, list, hash(api, "s"), "s") {
            if type_inherits_named(unsafe { (*shader).t }, "ui.win.MapFowShader") {
                return true;
            }
        }
        node = dyn_get_object(api, list, hash(api, "next"), "next");
    }
    false
}
unsafe extern "system" fn fog_bitmap_detour(bitmap: *mut VDynamic, ctx: *mut VDynamic) {
    let addr = ORIGINAL_MAP_BITMAP_DRAW.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: FogBitmapFn = unsafe { std::mem::transmute(addr) };
    if VISUAL_FOG_DISABLED.load(Ordering::Acquire) {
        if let Ok(api) = resolve_hashlink() {
            if bitmap_has_map_fog(api, bitmap) {
                if !FOG_MAP_SEEN.swap(true, Ordering::Relaxed) {
                    log_line("F8: skipped MapFowShader overlay");
                }
                return;
            }
        }
    }
    // The optional viewer matrix affects only its live portrait bitmap
    // and restores it immediately. Fog suppression above is unchanged.
    let preview_scope=preview_bitmap_matrix(bitmap);
    unsafe { original(bitmap, ctx); }
    drop(preview_scope);
}


// MiniMap.init loads only the baked 2048px tiles intersecting state.fowBounds.
// Expand the four numeric bounds for the duration of the ordinary map
// initialization/update only. Do not call exploration/network setters or
// alter fow bytes, locations, achievements or discovery flags.
static ORIGINAL_FULL_MAP_INIT: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL_FULL_MAP_UPDATE: AtomicIsize = AtomicIsize::new(0);
type FullMapInitFn = unsafe extern "system" fn(*mut VDynamic);

fn install_checked_map_detour(target: usize, detour: *const c_void, original: &AtomicIsize) -> Result<(), String> {
    let bytes = unsafe { slice::from_raw_parts(target as *const u8, 64) };
    let mut decoder = Decoder::with_ip(64, bytes, target as u64, DecoderOptions::NONE);
    let mut len = 0usize;
    while decoder.can_decode() && len < PATCH_JUMP_SIZE {
        let ins = decoder.decode();
        if ins.is_invalid() || ins.is_ip_rel_memory_operand() ||
            ins.flow_control() != iced_x86::FlowControl::Next {
            return Err("map detour refused non-relocatable entry instruction".to_string());
        }
        len += ins.len();
    }
    if len < PATCH_JUMP_SIZE { return Err("map detour entry too short".to_string()); }
    // A RIP-indirect absolute jump preserves RAX and all other registers
    // when returning to the copied function. No relocation is needed for
    // the checked straight-line prologue.
    let trampoline = unsafe {
        VirtualAlloc(null_mut(), len + 14, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE)
    } as *mut u8;
    if trampoline.is_null() { return Err("map trampoline allocation failed".to_string()); }
    unsafe {
        copy_nonoverlapping(target as *const u8, trampoline, len);
        let tail = trampoline.add(len);
        copy_nonoverlapping([0xFFu8, 0x25, 0, 0, 0, 0].as_ptr(), tail, 6);
        std::ptr::write_unaligned(tail.add(6) as *mut u64, (target + len) as u64);
        FlushInstructionCache(GetCurrentProcess(), trampoline as *const c_void, len + 14);
    }
    let suspended = suspend_other_threads()?;
    // Publish before other threads are allowed to enter the hook.
    original.store(trampoline as isize, Ordering::Release);
    let result = patch_code(target as *mut u8, len, detour);
    if result.is_err() { original.store(0, Ordering::Release); }
    resume_threads(&suspended);
    result
}
fn ensure_full_map_hooks(api: &HashLinkApi) -> Result<(), String> {
    let runtime = find_runtime_context(api)?;
    if ORIGINAL_FULL_MAP_INIT.load(Ordering::Acquire) == 0 {
        let site = find_method_site_from_metadata(&runtime, "ui.win.MiniMap", "init")
            .ok_or_else(|| "could not locate MiniMap.init".to_string())?;
        install_checked_map_detour(site.start, full_map_init_detour as *const c_void, &ORIGINAL_FULL_MAP_INIT)?;
        log_line("F8: installed checked MiniMap.init tile loading hook");
    }
    if ORIGINAL_FULL_MAP_UPDATE.load(Ordering::Acquire) == 0 {
        let site = find_method_site_from_metadata(&runtime, "ui.win.MiniMap", "update")
            .ok_or_else(|| "could not locate MiniMap.update".to_string())?;
        install_checked_map_detour(site.start, full_map_update_detour as *const c_void, &ORIGINAL_FULL_MAP_UPDATE)?;
        log_line("F8: installed checked MiniMap.update panning hook");
    }
    Ok(())
}
struct ScopedMapBounds {
    api: &'static HashLinkApi,
    bounds: *mut VDynamic,
    keys: [i32; 4],
    original: [f64; 4],
}
impl Drop for ScopedMapBounds {
    fn drop(&mut self) {
        for (key, value) in self.keys.into_iter().zip(self.original) {
            write_number_field(self.api, self.bounds, key, value);
        }
    }
}
fn expand_map_bounds(map: *mut VDynamic) -> Option<ScopedMapBounds> {
    if !VISUAL_FOG_DISABLED.load(Ordering::Acquire) ||
        ORIGINAL_MAP_BITMAP_DRAW.load(Ordering::Acquire) == 0 || map.is_null() {
        return None;
    }
    let api = resolve_hashlink().ok()?;
    // Only the ordinary map; never affect travel/quest-specific subclasses.
    let ty = unsafe { (*map).t };
    if ty.is_null() || unsafe { (*ty).kind } != TYPE_KIND_OBJ { return None; }
    let obj = unsafe { (*ty).data as *mut HlTypeObj };
    if obj.is_null() || read_utf16_ptr(unsafe { (*obj).name }, 128).as_deref() != Some("ui.win.MiniMap") {
        return None;
    }
    let game = dyn_get_object(api, map, hash(api, "game"), "game")?;
    let state = dyn_get_object(api, game, hash(api, "state"), "state")?;
    let bounds = dyn_get_object(api, state, hash(api, "fowBounds"), "fowBounds")?;
    if !type_inherits_named(unsafe { (*bounds).t }, "hxbit.ObjProxy_OxMax_Float_xMin_Float_yMax_Float_yMin_Float") {
        return None;
    }
    let world = dyn_get_object(api, game, hash(api, "world"), "world")?;
    let mesh = dyn_get_object(api, world, hash(api, "mesh"), "mesh")?;
    let size_key = hash(api, "fowSize");
    let size_ty = lookup_field_type(unsafe { (*mesh).t }, size_key, "fowSize")?;
    if unsafe { (*size_ty).kind } != 3 { return None; }
    let size = unsafe { (api.dyn_geti)(mesh, size_key, size_ty) };
    if !(1..=65536).contains(&size) { return None; }
    let names = ["xMin", "yMin", "xMax", "yMax"];
    let keys = names.map(|name| hash(api, name));
    for (name, key) in names.into_iter().zip(keys) {
        let field_ty = lookup_field_type(unsafe { (*bounds).t }, key, name)?;
        if unsafe { (*field_ty).kind } != 6 { return None; }
    }
    let original = keys.map(|key| unsafe { (api.dyn_getd)(bounds, key) });
    if !original.iter().all(|v| v.is_finite()) { return None; }
    let extent = size as f64;
    let expanded = [original[0].min(0.0), original[1].min(0.0),
                    original[2].max(extent), original[3].max(extent)];
    let scope = ScopedMapBounds { api, bounds, keys, original };
    for (key, value) in keys.into_iter().zip(expanded) {
        write_number_field(api, bounds, key, value);
    }
    Some(scope)
}
unsafe extern "system" fn full_map_init_detour(map: *mut VDynamic) {
    let addr = ORIGINAL_FULL_MAP_INIT.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: FullMapInitFn = unsafe { std::mem::transmute(addr) };
    let scope = expand_map_bounds(map);
    if let Some(ref scope) = scope {
        log_line(&format!("F8: expanded tile-loading bounds from {:?}", scope.original));
    }
    unsafe { original(map); }
    if scope.is_some() {
        drop(scope);
        log_line("F8: original exploration bounds restored after map init");
    }
}
unsafe extern "system" fn full_map_update_detour(map: *mut VDynamic, dt: f64) {
    let addr = ORIGINAL_FULL_MAP_UPDATE.load(Ordering::Acquire);
    if addr == 0 { return; }
    let original: GameUpdateFn = unsafe { std::mem::transmute(addr) };
    let scope = expand_map_bounds(map);
    unsafe { original(map, dt); }
    drop(scope);
}


// Deployment spots are separate battle.UnitSlot 3D objects, not HUDs.
// Read state.unitSlots using the game's own ArrayObj.getDyn, hide only
// the model's visible flag (bit 2), and restore it before the next
// simulation frame. Do not modify the slot, its unit, or interaction.
type SlotArrayGetFn = unsafe extern "system" fn(*mut VDynamic, i32) -> *mut VDynamic;
static SLOT_ARRAY_GET: OnceLock<usize> = OnceLock::new();
static SLOT_MODELS_LOGGED: AtomicBool = AtomicBool::new(false);
thread_local! {
    static HIDDEN_SLOT_MODELS: std::cell::RefCell<Vec<(usize, usize, usize)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
fn live_battle_slot_models(api: &HashLinkApi, game: *mut VDynamic) -> Vec<(usize, usize, *mut VDynamic)> {
    let mut result = Vec::new();
    let Some(battle) = active_battle(api, game) else { return result; };
    let Some(state) = dyn_get_object(api, battle, hash(api, "state"), "state") else { return result; };
    if !type_inherits_named(unsafe { (*state).t }, "battle.State") { return result; }
    let Some(slots) = dyn_get_object(api, state, hash(api, "unitSlots"), "unitSlots") else { return result; };
    let ty = unsafe { (*slots).t };
    if !type_inherits_named(ty, "hl.types.ArrayObj") { return result; }
    let key = hash(api, "length");
    let Some(length_ty) = lookup_field_type(ty, key, "length") else { return result; };
    if unsafe { (*length_ty).kind } != 3 { return result; }
    let length = unsafe { (api.dyn_geti)(slots, key, length_ty) };
    if !(1..=512).contains(&length) { return result; }
    let addr = if let Some(&addr) = SLOT_ARRAY_GET.get() {
        addr
    } else {
        let Ok(runtime) = find_runtime_context(api) else { return result; };
        let Some(site) = find_method_site_from_metadata(&runtime, "hl.types.ArrayObj", "getDyn") else { return result; };
        let _ = SLOT_ARRAY_GET.set(site.start);
        site.start
    };
    let get: SlotArrayGetFn = unsafe { std::mem::transmute(addr) };
    for i in 0..length {
        let slot = unsafe { get(slots, i) };
        if slot.is_null() || !type_inherits_named(unsafe { (*slot).t }, "battle.UnitSlot") { continue; }
        let Some(obj) = dyn_get_object(api, slot, hash(api, "obj"), "obj") else { continue; };
        if type_inherits_named(unsafe { (*obj).t }, "h3d.scene.Object") {
            result.push((battle as usize, slot as usize, obj));
        }
    }
    result
}
fn set_slot_model_visible(api: &HashLinkApi, obj: *mut VDynamic, visible: bool) -> bool {
    let key = hash(api, "flags");
    let Some(ty) = lookup_field_type(unsafe { (*obj).t }, key, "flags") else { return false; };
    if unsafe { (*ty).kind } != 3 { return false; }
    let flags = unsafe { (api.dyn_geti)(obj, key, ty) };
    let new_flags = if visible { flags | 2 } else { flags & !2 };
    if flags == new_flags { return false; }
    unsafe { (api.dyn_seti)(obj, key, ty, new_flags); }
    true
}
fn restore_battle_slot_models(game: *mut VDynamic) {
    let hidden = HIDDEN_SLOT_MODELS.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if hidden.is_empty() { return; }
    let Ok(api) = resolve_hashlink() else { return; };
    for (battle, slot, obj) in live_battle_slot_models(api, game) {
        if hidden.contains(&(battle, slot, obj as usize)) {
            set_slot_model_visible(api, obj, true);
        }
    }
}
fn hide_battle_slot_models(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else { return; };
    let mut hidden = Vec::new();
    for (battle, slot, obj) in live_battle_slot_models(api, game) {
        if set_slot_model_visible(api, obj, false) {
            hidden.push((battle, slot, obj as usize));
        }
    }
    if !hidden.is_empty() && !SLOT_MODELS_LOGGED.swap(true, Ordering::Relaxed) {
        log_line(&format!("Photo Mode: hidden {} battle deployment slot model(s)", hidden.len()));
    }
    HIDDEN_SLOT_MODELS.with(|s| *s.borrow_mut() = hidden);
}


// Battle-only visual cleanup. Windows and warning geometry are resolved
// from live game objects, not from stale addresses or gameplay flags.
// Restore just the visibility bits that we changed before simulation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BattleExtraKind { Passive, Objectives, Zone, Range }
#[derive(Clone, Copy, PartialEq, Eq)]
struct BattleExtraId { battle: usize, owner: usize, object: usize, kind: BattleExtraKind }
thread_local! {
    static BATTLE_EXTRA_HIDDEN: std::cell::RefCell<Vec<BattleExtraId>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
static BATTLE_EXTRA_LOGGED: AtomicUsize = AtomicUsize::new(0);
fn battle_visual_array(api: &HashLinkApi, owner: *mut VDynamic, name: &str) -> Vec<*mut VDynamic> {
    let Some(array) = dyn_get_object(api, owner, hash(api, name), name) else { return Vec::new(); };
    let ty = unsafe { (*array).t };
    if !type_inherits_named(ty, "hl.types.ArrayObj") { return Vec::new(); }
    let key = hash(api, "length");
    let Some(length_ty) = lookup_field_type(ty, key, "length") else { return Vec::new(); };
    if unsafe { (*length_ty).kind } != 3 { return Vec::new(); }
    let length = unsafe { (api.dyn_geti)(array, key, length_ty) };
    if !(1..=8192).contains(&length) { return Vec::new(); }
    let addr = if let Some(&addr) = SLOT_ARRAY_GET.get() {
        addr
    } else {
        let Ok(runtime) = find_runtime_context(api) else { return Vec::new(); };
        let Some(site) = find_method_site_from_metadata(&runtime, "hl.types.ArrayObj", "getDyn") else { return Vec::new(); };
        let _ = SLOT_ARRAY_GET.set(site.start);
        site.start
    };
    let get: SlotArrayGetFn = unsafe { std::mem::transmute(addr) };
    (0..length).filter_map(|i| {
        let p = unsafe { get(array, i) };
        if p.is_null() { None } else { Some(p) }
    }).collect()
}
// Character overview (ui.win.UnitInfo), Fardensa bytecode init #15186:
 // tabContent > character > section > content > portrait > unitView.
 // Hide the sibling branches of unitView along this exact path. This
 // also covers the unbound level-up/menu/class labels constructed by
 // domkit, while preserving the scene and all other overview columns.
#[derive(Clone, Copy, PartialEq, Eq)]
struct PreviewVisual {
    window: usize,
    object: usize,
}
thread_local! {
    static PREVIEW_HIDDEN: std::cell::RefCell<Vec<PreviewVisual>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
fn preview_parent(api: &HashLinkApi, obj: *mut VDynamic) -> Option<*mut VDynamic> {
    if !type_inherits_named(unsafe { (*obj).t }, "h2d.Object") { return None; }
    let p = dyn_get_object(api, obj, hash(api,"parent"), "parent")?;
    if !type_inherits_named(unsafe { (*p).t }, "h2d.Object") || p == obj { return None; }
    Some(p)
}
fn preview_descends_from(api: &HashLinkApi, mut obj: *mut VDynamic, root: *mut VDynamic) -> bool {
    for _ in 0..24 {
        if obj == root { return true; }
        let Some(p) = preview_parent(api,obj) else { return false; };
        obj = p;
    }
    false
}
fn preview_windows(api: &HashLinkApi, game: *mut VDynamic) -> Vec<*mut VDynamic> {
    let mut owners = Vec::new();
    if let Some(mode) = dyn_get_object(api,game,hash(api,"mode"),"mode") { owners.push(mode); }
    for name in ["ui","globalUI"] {
        if let Some(ui) = dyn_get_object(api,game,hash(api,name),name) { owners.push(ui); }
    }
    let mut out = Vec::new();
    for owner in owners {
        let mut candidates = battle_visual_array(api,owner,"windows");
        if let Some(w) = dyn_get_object(api,owner,hash(api,"currentWindow"),"currentWindow") {
            candidates.push(w);
        }
        for w in candidates {
            if type_inherits_named(unsafe { (*w).t },"ui.win.UnitInfo") && !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}
fn character_preview_visuals(api: &HashLinkApi, window: *mut VDynamic) -> Vec<PreviewVisual> {
    let Some(view) = dyn_get_object(api,window,hash(api,"unitView"),"unitView") else { return Vec::new(); };
    if !type_inherits_named(unsafe { (*view).t },"ui.comp.Scene") { return Vec::new(); }
    let mut path = vec![view];
    // Exactly four ancestors: portrait, content, section, character.
    for _ in 0..4 {
        let Some(parent) = preview_parent(api,*path.last().unwrap()) else { return Vec::new(); };
        if path.contains(&parent) { return Vec::new(); }
        path.push(parent);
    }
    let root = path[4];
    // Validate the column from actual bound fields. Never hide a whole
    // window or another column if a later build changes the hierarchy.
    let Some(name) = dyn_get_object(api,window,hash(api,"unitName"),"unitName") else { return Vec::new(); };
    if !preview_descends_from(api,name,root) || preview_descends_from(api,name,view) { return Vec::new(); }
    if !preview_descends_from(api,root,window) { return Vec::new(); }
    if let Some(mount) = dyn_get_object(api,window,hash(api,"mountContent"),"mountContent") {
        if !preview_descends_from(api,mount,root) { return Vec::new(); }
    }
    for field in ["healthBars","skillContent","scrollarea","progress_skill","progress","level","xp"] {
        if let Some(other) = dyn_get_object(api,window,hash(api,field),field) {
            if preview_descends_from(api,other,root) { return Vec::new(); }
        }
    }
    let mut out = Vec::new();
    for pair in path.windows(2) {
        let child = pair[0];
        let parent = pair[1];
        let children = battle_visual_array(api,parent,"children");
        if !children.contains(&child) || children.len()>128 { return Vec::new(); }
        // Heaps Flow creates its styled background as a separate
        // h2d.ScaleGrid child. It is not a character overlay. Preserve
        // the actual background object of each model-path container,
        // including its border, rather than hiding every sibling.
        let background = if type_inherits_named(unsafe { (*parent).t },"h2d.Flow") {
            dyn_get_object(api,parent,hash(api,"background"),"background")
                .filter(|p| type_inherits_named(unsafe { (*(*p)).t },"h2d.ScaleGrid"))
        } else { None };
        for sibling in children {
            if sibling == child || Some(sibling) == background
                || !type_inherits_named(unsafe { (*sibling).t },"h2d.Object") { continue; }
            if preview_parent(api,sibling) != Some(parent) { continue; }
            let id = PreviewVisual { window: window as usize, object: sibling as usize };
            if !out.contains(&id) { out.push(id); }
        }
    }
    out
}
fn preview_set_visible(api: &HashLinkApi, obj: *mut VDynamic, visible: bool) -> bool {
    let key = hash(api,"visible");
    let Some(ty) = lookup_field_type(unsafe { (*obj).t },key,"visible") else { return false; };
    if unsafe { (*ty).kind } != 7 { return false; }
    let old = unsafe { (api.dyn_geti)(obj,key,ty) } != 0;
    if old == visible { return false; }
    // Draw visibility only: do not call set_visible, which can reflow
    // the portrait column and change the size/position of the model.
    unsafe { (api.dyn_seti)(obj,key,ty,if visible {1} else {0}); }
    true
}
fn restore_character_preview(game: *mut VDynamic) {
    let old = PREVIEW_HIDDEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if old.is_empty() { return; }
    let Ok(api) = resolve_hashlink() else { return; };
    for window in preview_windows(api,game) {
        for id in character_preview_visuals(api,window) {
            if old.contains(&id) { preview_set_visible(api,id.object as *mut VDynamic,true); }
        }
    }
}
fn update_character_preview(game: *mut VDynamic) {
    // There is no longer a standalone overlay toggle in the normal
    // overview. Hide icons only inside the active F6/F7 viewer.
    if !large_preview_visible() { return; }
    let Some(layout)=LARGE_PREVIEW_LAYOUT.with(|s|s.get()) else {return;};
    let Ok(api) = resolve_hashlink() else { return; };
    let mut hidden = Vec::new();
    for window in preview_windows(api,game) {
        if window as usize!=layout.window {continue;}
        for id in character_preview_visuals(api,window) {
            if preview_set_visible(api,id.object as *mut VDynamic,false) { hidden.push(id); }
        }
    }
    PREVIEW_HIDDEN.with(|s| *s.borrow_mut() = hidden);
}

// F6: independent enlarged, high-resolution presentation of the
// existing UnitInfo portrait. Keep the original framing/aspect ratio,
// render the scene at a larger texture size, and fit the whole column
// into the current logical UI viewport. No changes to the unit model.
#[derive(Clone, Copy)]
struct LargePreviewLayout {
    window: usize,
    root: usize,
    original: [f64;4],
    written: [f64;4],
}
#[derive(Clone, Copy)]
struct LargePreviewTexture {
    window: usize,
    view: usize,
    display: usize,
    original: [f64;4],
    native_size: [i32;2],
}
#[derive(Clone, Copy)]
struct LargePreviewDraw {
    display: usize,
    rect: [f64;4],
}
thread_local! {
    // 0 normal, 1 portrait, 2 wide.
    static LARGE_PREVIEW_MODE: Cell<usize> = const { Cell::new(0) };
    static LARGE_PREVIEW_LAYOUT: Cell<Option<LargePreviewLayout>> = const { Cell::new(None) };
    static LARGE_PREVIEW_TEXTURE: Cell<Option<LargePreviewTexture>> = const { Cell::new(None) };
    static LARGE_PREVIEW_DRAW: Cell<Option<LargePreviewDraw>> = const { Cell::new(None) };
    // Capture the normal portrait aspect once, before resizing its
    // render texture. Do not feed subsequent reflow sizes back into
    // the viewer's target viewport.
    static LARGE_PREVIEW_ASPECT: Cell<Option<(usize,usize,f64)>> = const { Cell::new(None) };
    static LARGE_PREVIEW_BACKGROUND: Cell<usize> = const { Cell::new(0) };
    static PREVIEW_PITCH_LAST: Cell<i32> = const { Cell::new(0) };
    static PREVIEW_CAMERA_FAILED: Cell<bool> = const { Cell::new(false) };
    static LARGE_PREVIEW_DRAW_LOGGED: Cell<bool> = const { Cell::new(false) };
    static LARGE_PREVIEW_HIDDEN: std::cell::RefCell<Vec<PreviewVisual>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static LARGE_PREVIEW_FAILED: Cell<bool> = const { Cell::new(false) };
}
static PREVIEW_RESIZE_FN: OnceLock<usize> = OnceLock::new();
fn large_preview_visible() -> bool {
    LARGE_PREVIEW_MODE.with(|v| v.get()!=0) && LARGE_PREVIEW_LAYOUT.with(|v| v.get().is_some())
}
fn preview_number(api: &HashLinkApi, obj: *mut VDynamic, name: &str) -> Option<f64> {
    let key = hash(api,name);
    let ty = lookup_field_type(unsafe { (*obj).t },key,name)?;
    if unsafe { (*ty).kind } != 6 { return None; }
    let value = unsafe { (api.dyn_getd)(obj,key) };
    value.is_finite().then_some(value)
}
fn preview_int(api: &HashLinkApi, obj: *mut VDynamic, name: &str) -> Option<i32> {
    let key = hash(api,name);
    let ty = lookup_field_type(unsafe { (*obj).t },key,name)?;
    if unsafe { (*ty).kind } != 3 { return None; }
    Some(unsafe { (api.dyn_geti)(obj,key,ty) })
}
fn preview_bool(api: &HashLinkApi, obj: *mut VDynamic, name: &str) -> Option<bool> {
    let key = hash(api,name);
    let ty = lookup_field_type(unsafe { (*obj).t },key,name)?;
    if unsafe { (*ty).kind } != 7 { return None; }
    Some(unsafe { (api.dyn_geti)(obj,key,ty) } != 0)
}
fn preview_mark_transform(api: &HashLinkApi, obj: *mut VDynamic) {
    let key = hash(api,"posChanged");
    if let Some(ty) = lookup_field_type(unsafe { (*obj).t },key,"posChanged") {
        if unsafe { (*ty).kind } == 7 {
            unsafe { (api.dyn_seti)(obj,key,ty,1); }
        }
    }
}
fn preview_transform(api: &HashLinkApi, obj: *mut VDynamic) -> Option<[f64;4]> {
    Some([preview_number(api,obj,"x")?,preview_number(api,obj,"y")?,
          preview_number(api,obj,"scaleX")?,preview_number(api,obj,"scaleY")?])
}
type PreviewFloatSetter = unsafe extern "system" fn(*mut VDynamic,f64)->f64;
static PREVIEW_TRANSFORM_SETTERS: OnceLock<[usize;4]> = OnceLock::new();
fn preview_transform_setters(api: &HashLinkApi) -> Option<[usize;4]> {
    if let Some(&v)=PREVIEW_TRANSFORM_SETTERS.get() { return Some(v); }
    let rt=find_runtime_context(api).ok()?;
    let mut out=[0usize;4];
    for (i,name) in ["set_x","set_y","set_scaleX","set_scaleY"].into_iter().enumerate() {
        out[i]=find_method_site_from_metadata(&rt,"h2d.Object",name)?.start;
    }
    let _=PREVIEW_TRANSFORM_SETTERS.set(out);
    Some(out)
}
fn preview_write_transform(api: &HashLinkApi, obj: *mut VDynamic, v: [f64;4]) {
    if let Some(setters)=preview_transform_setters(api) {
        for (addr,value) in setters.into_iter().zip(v) {
            let set: PreviewFloatSetter=unsafe { std::mem::transmute(addr) };
            unsafe { set(obj,value); }
        }
    } else {
        for (name,value) in ["x","y","scaleX","scaleY"].into_iter().zip(v) {
            write_number_field(api,obj,hash(api,name),value);
        }
        preview_mark_transform(api,obj);
    }
}
fn preview_write_scale(api: &HashLinkApi, obj: *mut VDynamic, v: [f64;2]) {
    if let Some(setters)=preview_transform_setters(api) {
        for (addr,value) in setters[2..].iter().copied().zip(v) {
            let set: PreviewFloatSetter=unsafe { std::mem::transmute(addr) };
            unsafe { set(obj,value); }
        }
    } else {
        for (name,value) in ["scaleX","scaleY"].into_iter().zip(v) {
            write_number_field(api,obj,hash(api,name),value);
        }
        preview_mark_transform(api,obj);
    }
}
fn preview_matches<const N: usize>(a: [f64;N], b: [f64;N]) -> bool {
    a.into_iter().zip(b).all(|(a,b)| (a-b).abs()<0.00001)
}
fn large_preview_parts(api: &HashLinkApi, window: *mut VDynamic) -> Option<(*mut VDynamic,*mut VDynamic)> {
    let view = dyn_get_object(api,window,hash(api,"unitView"),"unitView")?;
    if !type_inherits_named(unsafe { (*view).t },"ui.comp.Scene") { return None; }
    let mut root=view;
    for _ in 0..4 { root=preview_parent(api,root)?; }
    let name=dyn_get_object(api,window,hash(api,"unitName"),"unitName")?;
    if !preview_descends_from(api,name,root) || !preview_descends_from(api,root,window)
        || !type_inherits_named(unsafe { (*root).t },"h2d.Flow") { return None; }
    Some((view,root))
}
fn large_preview_siblings(api: &HashLinkApi, window: *mut VDynamic, mut child: *mut VDynamic) -> Vec<PreviewVisual> {
    let mut out=Vec::new();
    for _ in 0..16 {
        if child==window { return out; }
        let Some(parent)=preview_parent(api,child) else { break; };
        let children=battle_visual_array(api,parent,"children");
        if !children.contains(&child) || children.len()>128 { break; }
        for sibling in children {
            if sibling!=child && preview_parent(api,sibling)==Some(parent) {
                let id=PreviewVisual{window:window as usize,object:sibling as usize};
                if !out.contains(&id) { out.push(id); }
            }
        }
        child=parent;
    }
    Vec::new()
}
// Exact HLB7 callback used by ui.comp.Scene onAfterReflow. Its 51
// bytecode operations allocate a color texture, matching depth buffer,
// and set the display bitmap's tile from Flow inner width and height.
// Resolve through the validated function table, not a native address.
fn resolve_preview_resize(api: &HashLinkApi) -> Option<CameraMatrixUpdateFn> {
    if let Some(&addr)=PREVIEW_RESIZE_FN.get() {
        return Some(unsafe { std::mem::transmute(addr) });
    }
    let rt=find_runtime_context(api).ok()?;
    let regions=collect_regions();
    let code=CodeMetadata::read(&regions,rt.code)?;
    if code.version!=7 { return None; }
    let idx=read_usize_if_readable(&regions,rt.module+HL_MODULE_FUNCTIONS_INDEXES_OFFSET)?;
    let ptr=read_usize_if_readable(&regions,rt.module+HL_MODULE_FUNCTIONS_PTRS_OFFSET)?;
    let fi=hlb7_profile(code.nfunctions)?.preview_resize;
    if fi>=code.nfunctions.checked_add(code.nnatives)? { return None; }
    let mi=read_i32_if_readable(&regions,idx+fi*4)?;
    if mi<0 || mi as usize>=code.nfunctions { return None; }
    let f=unsafe { &*(code.functions as *const HlFunctionV7).add(mi as usize) };
    if f.findex!=fi as i32 || f.nops!=51 || f.nregs!=18 { return None; }
    let addr=read_usize_if_readable(&regions,ptr+fi*size_of::<usize>())?;
    if addr==0 || !is_range_readable(&regions,addr,64) { return None; }
    let _=PREVIEW_RESIZE_FN.set(addr);
    Some(unsafe { std::mem::transmute(addr) })
}
fn preview_texture_size(api: &HashLinkApi, view: *mut VDynamic) -> Option<[i32;2]> {
    let tex=dyn_get_object(api,view,hash(api,"renderTexture"),"renderTexture")?;
    if !type_inherits_named(unsafe { (*tex).t },"h3d.mat.Texture") { return None; }
    Some([preview_int(api,tex,"width")?,preview_int(api,tex,"height")?])
}
fn preview_inner_size(api: &HashLinkApi, view: *mut VDynamic) -> Option<([f64;2],[i32;2])> {
    if preview_bool(api,view,"needReflow")? { return None; }
    let outer=[preview_number(api,view,"calculatedWidth")?,preview_number(api,view,"calculatedHeight")?];
    let padding=[preview_int(api,view,"paddingLeft")?+preview_int(api,view,"paddingRight")?,
                 preview_int(api,view,"paddingTop")?+preview_int(api,view,"paddingBottom")?];
    // get_innerWidth/Height use ceil(calculatedSize - epsilon) - padding.
    let inner=[(outer[0]-0.0001).ceil() as i32-padding[0],(outer[1]-0.0001).ceil() as i32-padding[1]];
    if inner.iter().any(|&v| !(32..=4096).contains(&v)) { return None; }
    Some((outer,inner))
}
struct PreviewResizeScope {
    api: &'static HashLinkApi,
    view: *mut VDynamic,
    outer: [f64;2],
}
impl Drop for PreviewResizeScope {
    fn drop(&mut self) {
        write_number_field(self.api,self.view,hash(self.api,"calculatedWidth"),self.outer[0]);
        write_number_field(self.api,self.view,hash(self.api,"calculatedHeight"),self.outer[1]);
    }
}
fn resize_preview_texture(api: &'static HashLinkApi, view: *mut VDynamic, desired: [i32;2]) -> Option<[i32;2]> {
    let (outer,inner)=preview_inner_size(api,view)?;
    if desired.iter().any(|&v| !(32..=4096).contains(&v)) { return None; }
    if preview_texture_size(api,view)==Some(desired) { return Some(desired); }
    let resize=resolve_preview_resize(api)?;
    let guard=PreviewResizeScope{api,view,outer};
    write_number_field(api,view,hash(api,"calculatedWidth"),outer[0]+(desired[0]-inner[0]) as f64);
    write_number_field(api,view,hash(api,"calculatedHeight"),outer[1]+(desired[1]-inner[1]) as f64);
    unsafe { resize(view); }
    drop(guard);
    preview_texture_size(api,view)
}
fn restore_large_preview_layout(game: *mut VDynamic) {
    LARGE_PREVIEW_BACKGROUND.with(|s|s.set(0));
    LARGE_PREVIEW_DRAW.with(|s|s.set(None));
    let layout=LARGE_PREVIEW_LAYOUT.with(|s| s.replace(None));
    let hidden=LARGE_PREVIEW_HIDDEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if layout.is_none() && hidden.is_empty() { return; }
    let Ok(api)=resolve_hashlink() else { return; };
    for window in preview_windows(api,game) {
        let Some((_,root))=large_preview_parts(api,window) else { continue; };
        if let Some(old)=layout {
            if old.window==window as usize && old.root==root as usize {
                // Flow can reset x/y during reflow while leaving scale
                // untouched. Restore each coordinate independently so
                // scale cannot accumulate or leak to the normal overview.
                if let Some(mut now)=preview_transform(api,root) {
                    for i in 0..4 {
                        if (now[i]-old.written[i]).abs()<0.00001 || i>=2 {
                            now[i]=old.original[i];
                        }
                    }
                    preview_write_transform(api,root,now);
                }
            }
        }
        for id in large_preview_siblings(api,window,root) {
            if hidden.contains(&id) { preview_set_visible(api,id.object as *mut VDynamic,true); }
        }
    }
}
fn finish_large_preview(api: &'static HashLinkApi, windows: &[*mut VDynamic]) {
    LARGE_PREVIEW_BACKGROUND.with(|s|s.set(0));
    LARGE_PREVIEW_DRAW.with(|s|s.set(None));
    let Some(old)=LARGE_PREVIEW_TEXTURE.with(|s| s.replace(None)) else { return; };
    for &window in windows {
        if old.window!=window as usize { continue; }
        let Some((view,_))=large_preview_parts(api,window) else { continue; };
        if old.view!=view as usize { continue; }
        let Some(display)=dyn_get_object(api,view,hash(api,"display"),"display") else { continue; };
        if old.display!=display as usize { continue; }
        let _=resize_preview_texture(api,view,old.native_size);
        // F6 no longer modifies the bitmap's local position or scale.
        // Leave those under the control of the native Flow layout.
    }
}
fn apply_large_preview(api: &'static HashLinkApi, window: *mut VDynamic) -> Option<()> {
    let (view,root)=large_preview_parts(api,window)?;
    let parent=preview_parent(api,root)?;
    let mut scene=parent;
    for _ in 0..24 {
        if type_inherits_named(unsafe { (*scene).t },"h2d.Scene") { break; }
        scene=preview_parent(api,scene)?;
    }
    if !type_inherits_named(unsafe { (*scene).t },"h2d.Scene") { return None; }
    let sw=preview_int(api,scene,"width")? as f64;
    let sh=preview_int(api,scene,"height")? as f64;
    let rw=preview_number(api,root,"calculatedWidth")?;
    let rh=preview_number(api,root,"calculatedHeight")?;
    let pa=preview_number(api,parent,"matA")?;
    let pd=preview_number(api,parent,"matD")?;
    let px=preview_number(api,parent,"absX")?;
    let py=preview_number(api,parent,"absY")?;
    if preview_number(api,parent,"matB")?.abs()>0.0001 || preview_number(api,parent,"matC")?.abs()>0.0001 { return None; }
    let original=preview_transform(api,root)?;
    if [sw,sh,rw,rh,pa,pd,original[2],original[3]].iter().any(|&v| v<=0.0001) { return None; }
    // Freeze the portrait aspect while the viewer is open. Flow's
    // calculatedWidth may change after the render texture changes.
    // Recomputing the viewport from that width each frame made the
    // panel grow sideways. Only the screen dimensions may change.
    let aspect=LARGE_PREVIEW_ASPECT.with(|s|{
        if let Some((w,v,a))=s.get(){
            if w==window as usize && v==view as usize{return a;}
        }
        let a=rw*pa*original[2]/(rh*pd*original[3]);
        s.set(Some((window as usize,view as usize,a)));
        a
    });
    if !aspect.is_finite() || !(0.05..=10.0).contains(&aspect){return None;}
    let mode=LARGE_PREVIEW_MODE.with(|s|s.get());
    let visible_h=(0.94*sh).min(0.94*sw/aspect);
    let visible_w=if mode==2{0.94*sw}else{visible_h*aspect};
    let sx=visible_w/(rw*pa);
    let sy=visible_h/(rh*pd);
    if !(0.1..=8.0).contains(&sx) || !(0.1..=8.0).contains(&sy) { return None; }
    let written=[(sw*0.5-px)/pa-rw*sx*0.5,(sh*0.5-py)/pd-rh*sy*0.5,sx,sy];
    if !written.iter().all(|v| v.is_finite()) { return None; }
    let (_,inner)=preview_inner_size(api,view)?;
    let display=dyn_get_object(api,view,hash(api,"display"),"display")?;
    if !type_inherits_named(unsafe { (*display).t },"h2d.Bitmap") { return None; }
    let disp_transform=preview_transform(api,display)?;
    let old_texture=LARGE_PREVIEW_TEXTURE.with(|s| s.get());
    let previous=old_texture.filter(|s| s.window==window as usize && s.view==view as usize
        && s.display==display as usize);
    let base=previous.map_or(disp_transform,|s| s.original);
    if base[2]<=0.0001 || base[3]<=0.0001 { return None; }
    // The resized render target must have the aspect of the *displayed*
    // rectangle, not of the original narrow character card. Use an
    // equal pixel-density multiplier on both axes to preserve geometry.
    let density=1.5f64.min(4096.0/visible_w).min(4096.0/visible_h);
    let desired=[(visible_w*density).round() as i32,(visible_h*density).round() as i32];
    let actual=resize_preview_texture(api,view,desired)?;
    if actual.iter().any(|&v| !(32..=4096).contains(&v)) { return None; }
    // Do not resize or reposition the native bitmap via Flow transforms:
    // Bitmap.draw may use explicit width/height instead of texture size,
    // and Flow may overwrite its local coordinates during sync. Override
    // only its absolute draw matrix, for exactly one draw call.
    let native_size=previous.map_or(inner,|s|s.native_size);
    LARGE_PREVIEW_TEXTURE.with(|s| s.set(Some(LargePreviewTexture{
        window:window as usize,view:view as usize,display:display as usize,
        original:base,native_size,
    })));
    LARGE_PREVIEW_DRAW.with(|s|s.set(Some(LargePreviewDraw{
        display:display as usize,
        rect:[(sw-visible_w)*0.5,(sh-visible_h)*0.5,visible_w,visible_h],
    })));
    // Select the largest actual Flow background on the portrait path.
    // Do not change global alpha, the model material or any other UI.
    let mut largest=0.0;
    let mut background=0usize;
    let mut node=view;
    for _ in 0..5 {
        if type_inherits_named(unsafe { (*node).t },"h2d.Flow") {
            if let Some(bg)=dyn_get_object(api,node,hash(api,"background"),"background") {
                if type_inherits_named(unsafe { (*bg).t },"h2d.ScaleGrid") {
                    let area=preview_number(api,bg,"width").unwrap_or(0.0)
                        *preview_number(api,bg,"height").unwrap_or(0.0);
                    if area>largest { largest=area; background=bg as usize; }
                }
            }
        }
        if node==root { break; }
        let Some(parent)=preview_parent(api,node) else { break; };
        node=parent;
    }
    LARGE_PREVIEW_BACKGROUND.with(|s|s.set(background));
    preview_write_transform(api,root,written);
    LARGE_PREVIEW_LAYOUT.with(|s| s.set(Some(LargePreviewLayout{window:window as usize,root:root as usize,original,written})));
    let mut hidden=Vec::new();
    for id in large_preview_siblings(api,window,root) {
        if preview_set_visible(api,id.object as *mut VDynamic,false) { hidden.push(id); }
    }
    LARGE_PREVIEW_HIDDEN.with(|s| *s.borrow_mut()=hidden);
    if old_texture.is_none() {
        log_line(&format!("F6 viewer: logical screen={sw}x{sh}, viewport={visible_w}x{visible_h}, native texture={actual:?} (was {inner:?}), column={written:?}"));
    }
    Some(())
}
fn update_large_preview(game: *mut VDynamic) {
    let requested=LARGE_PREVIEW_PENDING.swap(0,Ordering::AcqRel);
    if requested==0 && LARGE_PREVIEW_MODE.with(|s|s.get())==0 { return; }
    let Ok(api)=resolve_hashlink() else { return; };
    let windows=preview_windows(api,game);
    if requested!=0 {
        LARGE_PREVIEW_FAILED.with(|s|s.set(false));
        LARGE_PREVIEW_DRAW_LOGGED.with(|s|s.set(false));
        PREVIEW_PITCH_LAST.with(|s|s.set(0));
        PREVIEW_CAMERA_FAILED.with(|s|s.set(false));
        PREVIEW_RENDER_SCOPE_LOGGED.store(false,Ordering::Relaxed);
        let mode=LARGE_PREVIEW_MODE.with(|s|{
            let v=if s.get()==requested || windows.is_empty(){0}else{requested};
            s.set(v);
            v
        });
        // A direct F6/F7 size switch keeps the current freecam pose and
        // zoom. The existing texture will resize to the new rectangle.
        log_line(&format!("F{}: character viewer mode={mode}",requested+5));
    }
    if windows.is_empty() || LARGE_PREVIEW_MODE.with(|s|s.get())==0 {
        LARGE_PREVIEW_MODE.with(|s|s.set(0));
        LARGE_PREVIEW_ASPECT.with(|s|s.set(None));
        finish_large_preview(api,&windows);
        return;
    }
    let window=*windows.last().unwrap();
    // Drop resources only from the currently live window. Do not retain
    // stale scene pointers across a character-window rebuild.
    if LARGE_PREVIEW_TEXTURE.with(|s|s.get()).map_or(false,|old| {
        large_preview_parts(api,window).map_or(true,|(v,_)| old.window!=window as usize||old.view!=v as usize)
    }) { finish_large_preview(api,&windows); }
    if apply_large_preview(api,window).is_none() {
        if !LARGE_PREVIEW_FAILED.with(|s|s.replace(true)) {
            log_line("F6 viewer: layout or native texture resize unavailable; retaining normal view");
        }
        finish_large_preview(api,&windows);
    }
}

// The UnitInfo unitView owns its own h3d.scene.Scene (s3d).
// Only move that scene's camera after native update/layout. Restore the
// exact previous pose before the next game update, preserving native
// animations and model rebuilds, and never write to the model/prefab.
#[derive(Clone, Copy, Default)]
struct PreviewFreecam {
    window: usize,
    view: usize,
    model: usize,
    unit: usize,
    camera: usize,
    // Stable world-space center of the actual rendered model, captured
    // once per model instance rather than following its animation.
    focus: Option<[f64;3]>,
    focus_retry: u32,
    humanoid: Option<bool>,
    pan: [f64;3],
    yaw: f64,
    pitch: f64,
    log_zoom: f64,
    applied: Option<CampApplied>,
}
thread_local! {
    static PREVIEW_FREECAM: Cell<PreviewFreecam> = Cell::new(PreviewFreecam::default());
}
static PREVIEW_CAMERA_MATRIX: OnceLock<usize> = OnceLock::new();
fn preview_camera_update_fn(api: &HashLinkApi) -> Option<CameraMatrixUpdateFn> {
    if let Some(&addr) = PREVIEW_CAMERA_MATRIX.get() {
        return Some(unsafe { std::mem::transmute(addr) });
    }
    let rt = find_runtime_context(api).ok()?;
    let site = find_method_site_from_metadata(&rt,"h3d.Camera","update")?;
    let _ = PREVIEW_CAMERA_MATRIX.set(site.start);
    Some(unsafe { std::mem::transmute(site.start) })
}
fn restore_preview_freecam(game: *mut VDynamic) {
    let mut state = PREVIEW_FREECAM.with(|s| s.get());
    let Some(applied) = state.applied.take() else { return; };
    PREVIEW_FREECAM.with(|s| s.set(state));
    let Ok(api) = resolve_hashlink() else { return; };
    for window in preview_windows(api,game) {
        if window as usize != state.window { continue; }
        let Some((view,_)) = large_preview_parts(api,window) else { continue; };
        if view as usize != state.view { continue; }
        let Some((camera,pos,target,_)) = scene_camera_vectors(api,view) else { continue; };
        if camera as usize != state.camera || pos as usize != applied.pos
            || target as usize != applied.target { continue; }
        let Some(keys) = camp_vector_keys(api,pos,target) else { continue; };
        let Some(refresh) = preview_camera_update_fn(api) else { continue; };
        let p = camp_read_vector(api,pos,keys);
        let t = camp_read_vector(api,target,keys);
        let mut changed = false;
        if preview_matches(p,applied.written_pos) {
            camp_write_vector(api,pos,keys,applied.base_pos);
            changed = true;
        }
        if preview_matches(t,applied.written_target) {
            camp_write_vector(api,target,keys,applied.base_target);
            changed = true;
        }
        if changed { unsafe { refresh(camera); } }
    }
}
// The uploaded HLB7 metadata confirms:
// h3d.scene.Object.getBounds #5881 (Object, Bounds, Object) -> Bounds.
// Bounds are in world coordinates when relativeTo is null.
type PreviewBoundsFn=unsafe extern "system" fn(*mut VDynamic,*mut VDynamic,*mut VDynamic)->*mut VDynamic;
static PREVIEW_BOUNDS_FN: OnceLock<usize>=OnceLock::new();
fn preview_model_focus(api:&HashLinkApi, view:*mut VDynamic, model:*mut VDynamic) -> Option<([f64;3],f64)> {
    if model.is_null() || !type_inherits_named(unsafe{(*model).t},"h3d.scene.Object"){return None;}
    let scene=dyn_get_object(api,view,hash(api,"s3d"),"s3d")?;
    if !type_inherits_named(unsafe{(*scene).t},"h3d.scene.Scene") || model==scene{return None;}
    // Never measure a world model or another scene.
    let mut node=model;
    let mut in_scene=false;
    for _ in 0..32{
        if node==scene{in_scene=true;break;}
        node=dyn_get_object(api,node,hash(api,"parent"),"parent")?;
        if !type_inherits_named(unsafe{(*node).t},"h3d.scene.Object"){return None;}
    }
    if !in_scene{return None;}
    let addr=if let Some(&v)=PREVIEW_BOUNDS_FN.get(){v}else{
        let rt=find_runtime_context(api).ok()?;
        let site=find_method_site_from_metadata(&rt,"h3d.scene.Object","getBounds")?;
        let _=PREVIEW_BOUNDS_FN.set(site.start);
        site.start
    };
    let get:PreviewBoundsFn=unsafe{std::mem::transmute(addr)};
    let bounds=unsafe{get(model,null_mut(),null_mut())};
    if bounds.is_null()||!type_inherits_named(unsafe{(*bounds).t},"h3d.col.Bounds"){return None;}
    let lo=[preview_number(api,bounds,"xMin")?,preview_number(api,bounds,"yMin")?,preview_number(api,bounds,"zMin")?];
    let hi=[preview_number(api,bounds,"xMax")?,preview_number(api,bounds,"yMax")?,preview_number(api,bounds,"zMax")?];
    if (0..3).any(|i|hi[i]<lo[i]){return None;}
    let size=(0..3).map(|i|(hi[i]-lo[i]).powi(2)).sum::<f64>().sqrt();
    if !size.is_finite()||!(0.001..=100000.0).contains(&size){return None;}
    let center=std::array::from_fn(|i|lo[i]+(hi[i]-lo[i])*0.5);
    if !center.iter().all(|v|v.is_finite()){return None;}
    Some((center,size))
}
// Reuse the already-tested battle key buffer guard. Only mask the
// vanilla Page keys during Game.update while a live viewer is active.
// The OS held-key sampling used by the viewer still sees both keys.
static PREVIEW_PAGE_MASK_LOGGED:AtomicBool=AtomicBool::new(false);
static PREVIEW_PAGE_MASK_FAILED:AtomicBool=AtomicBool::new(false);
fn begin_preview_page_keys(game:*mut VDynamic,active:bool)->Option<ScopedBattlePageKeys>{
    if !active{return None;}
    let api=resolve_hashlink().ok()?;
    if !preview_windows(api,game).into_iter().any(|w|large_preview_parts(api,w).is_some()){return None;}
    let scope=ScopedBattlePageKeys::begin(api);
    if scope.is_some(){
        if !PREVIEW_PAGE_MASK_LOGGED.swap(true,Ordering::Relaxed){
            log_line("F6/F7: scoped Page keys reserved for preview camera height");
        }
    }else if !PREVIEW_PAGE_MASK_FAILED.swap(true,Ordering::Relaxed){
        log_line("F6/F7: Page key mask unavailable; leaving vanilla selection enabled");
    }
    scope
}
// UnitInfo.init selects the default portrait prefab using exactly
// shownClass.get_isHumanoid. Use the same classification
// rather than assuming a particular angle means a human or animal.
type PreviewHumanoidFn=unsafe extern "system" fn(*mut VDynamic)->u8;
static PREVIEW_HUMANOID_FN:OnceLock<usize>=OnceLock::new();
fn preview_is_humanoid(api:&HashLinkApi,window:*mut VDynamic)->Option<bool>{
    let class=dyn_get_object(api,window,hash(api,"shownClass"),"shownClass")?;
    if !type_inherits_named(unsafe{(*class).t},"st.unit.UnitClassData"){return None;}
    let addr=if let Some(&v)=PREVIEW_HUMANOID_FN.get(){v}else{
        let rt=find_runtime_context(api).ok()?;
        let site=find_method_site_from_metadata(&rt,"st.unit.UnitClassData","get_isHumanoid")?;
        let _=PREVIEW_HUMANOID_FN.set(site.start);
        site.start
    };
    let get:PreviewHumanoidFn=unsafe{std::mem::transmute(addr)};
    Some(unsafe{get(class)}!=0)
}
// Rotate a vector first in elevation about the native camera's
// horizontal right axis, then in azimuth about world Z. Applying the
// identical rigid rotation to camera AND target relative to a model
// pivot preserves the authored framing when the offsets are zero.
fn preview_orbit_vector(v:[f64;3],yaw:f64,pitch:f64,base_yaw:f64)->[f64;3]{
    let (sb,cb)=base_yaw.sin_cos();
    let (sp,cp)=pitch.sin_cos();
    let forward=v[0]*cb+v[1]*sb;
    let right=-v[0]*sb+v[1]*cb;
    let forward2=forward*cp-v[2]*sp;
    let z=forward*sp+v[2]*cp;
    let (sy,cy)=(base_yaw+yaw).sin_cos();
    [forward2*cy-right*sy,forward2*sy+right*cy,z]
}
fn apply_preview_freecam(api: &HashLinkApi, window: *mut VDynamic, dt: f64, page_masked:bool) -> Option<()> {
    let (view,_) = large_preview_parts(api,window)?;
    let (camera,pos,target,_) = scene_camera_vectors(api,view)?;
    let refresh = preview_camera_update_fn(api)?;
    // Some civil portraits do not expose a model object on UnitInfo.
    // The live camera and unit identity suffice to scope the controls.
    let model = dyn_get_object(api,window,hash(api,"model"),"model").unwrap_or(null_mut());
    // UnitInfo.view is the actual entity field in the current HLB7 build.
    let unit = dyn_get_object(api,window,hash(api,"view"),"view").unwrap_or(null_mut());
    let keys = camp_vector_keys(api,pos,target)?;
    let p = camp_read_vector(api,pos,keys);
    let t = camp_read_vector(api,target,keys);
    if !p.iter().chain(t.iter()).all(|v| v.is_finite()) { return None; }
    let delta = std::array::from_fn::<_,3,_>(|i| p[i]-t[i]);
    let native_distance = delta.iter().map(|v| v*v).sum::<f64>().sqrt();
    if !native_distance.is_finite() || !(0.001..=100000.0).contains(&native_distance) { return None; }
    let mut state = PREVIEW_FREECAM.with(|s| s.get());
    if state.window != window as usize || state.view != view as usize
        || state.model != model as usize || state.unit != unit as usize
        || state.camera != camera as usize || key_held(VK_NUMPAD5) {
        state = PreviewFreecam { window:window as usize,view:view as usize,model:model as usize,
            unit:unit as usize,camera:camera as usize,..PreviewFreecam::default() };
        PREVIEW_FREECAM.with(|s| s.set(state));
    }
    if state.humanoid.is_none(){
        state.humanoid=preview_is_humanoid(api,window);
        if let Some(human)=state.humanoid{
            log_line(&format!("F6/F7 portrait classification: humanoid={human}"));
        }
    }
    // A window can be opened before its model and world-space bounds
    // are fully initialized. Retry every 30 frames until measured.
    // Log the fallback explicitly rather than silently orbiting a prefab.
    if state.focus.is_none() {
        if state.focus_retry % 30 == 0 {
            // Preserve a previously working model bound path. UnitInfo.init
            // removes its template model from the scene; the displayed
            // entity is UnitInfo.view.obj. Measure that live object only
            // when the original candidate fails the scene/bounds checks.
            let live_model=if unit.is_null(){null_mut()}else{
                dyn_get_object(api,unit,hash(api,"obj"),"obj").unwrap_or(null_mut())
            };
            let measured=preview_model_focus(api,view,model).map(|v|("template",v))
                .or_else(||preview_model_focus(api,view,live_model).map(|v|("live entity",v)));
            if let Some((source,(center,size)))=measured{
                let depth=(0..3).map(|i|(p[i]-center[i])*delta[i]/native_distance).sum::<f64>();
                if depth.is_finite()&&depth>0.001&&depth<100000.0
                    && size<native_distance*20.0 {
                    state.focus=Some(center);
                    log_line(&format!("F6/F7 pivot verified ({source}): center={center:?} size={size} native target={t:?} depth={depth} camera={p:?}"));
                } else if state.focus_retry==0 {
                    log_line(&format!("F6/F7 pivot rejected: center={center:?} size={size} depth={depth} native radius={native_distance}"));
                }
            } else if state.focus_retry==0 {
                log_line("F6/F7 pivot unavailable: waiting for valid live model bounds");
            }
        }
        state.focus_retry=state.focus_retry.wrapping_add(1);
    }
    let focus=state.focus.unwrap_or(t);
    // Keep the original viewing direction, but measure orbit radius at
    // the model's depth along that direction, not at a distant prefab
    // target. Translate the viewing axis through the model center.
    let focus_depth=(0..3).map(|i|(p[i]-focus[i])*delta[i]/native_distance).sum::<f64>();
    let distance=if state.focus.is_some() && focus_depth.is_finite() && focus_depth>0.001 {
        focus_depth.clamp(0.001,100000.0)
    }else{native_distance};
    let base_yaw = delta[1].atan2(delta[0]);
    let native_pitch = (delta[2]/native_distance).clamp(-1.0,1.0).asin();
    // Keep each humanoid's authored starting pose and projection.
    // Only confirmed non-humanoids use the common flatter elevation.
    // Unknown classifications conservatively use the native framing.
    let preserve_framing=state.humanoid!=Some(false);
    let base_pitch=if preserve_framing{native_pitch}else{0.10217157441174808_f64};
    let normalize_pitch = (native_pitch-base_pitch).abs()>0.00001;
    let pole = std::f64::consts::FRAC_PI_2-0.001;
    if !key_held(VK_NUMPAD0) && !key_held(VK_NUMPAD5) && dt.is_finite() && dt>0.0 {
        let dt=dt.min(0.1);
        // Inspection speed is scaled for a small portrait scene.
        let rate=0.65;
        state.yaw=(state.yaw+held_axis(VK_NUMPAD1,VK_NUMPAD3)*rate*dt)
            .rem_euclid(std::f64::consts::TAU);
        let pitch_axis=held_axis(VK_NUMPAD9,VK_NUMPAD7);
        // Fine pitch control for both portrait and wide character viewers.
        // Keep yaw, pan and zoom at their established rates.
        let pitch=pitch_axis*0.13*dt;
        if pitch!=0.0 {
            state.pitch=(base_pitch+state.pitch+pitch).clamp(-pole,pole)-base_pitch;
        }
        if PREVIEW_PITCH_LAST.with(|s|s.replace(pitch_axis as i32))!=pitch_axis as i32 && pitch_axis!=0.0 {
            log_line(&format!("F6 pitch input: axis={pitch_axis}, dt={dt}, base={base_pitch}, offset={}",state.pitch));
        }
        state.log_zoom=(state.log_zoom-held_axis(VK_NUMPAD_ADD,VK_NUMPAD_SUBTRACT)*rate*dt)
            .clamp(-2.302585092994046,1.6094379124341003);
        let x=held_axis(VK_NUMPAD6,VK_NUMPAD4);
        let y=held_axis(VK_NUMPAD8,VK_NUMPAD2);
        let z=if page_masked{held_axis(VK_PAGE_UP,VK_PAGE_DOWN)}else{0.0};
        let (sy,cy)=(base_yaw+state.yaw).sin_cos();
        // Z-up, viewing toward the pivot: right=(-sin,cos,0);
        // forward=(-cos,-sin,0). Keep PageUp/Down independent.
        let norm=(x*x+y*y+z*z).sqrt().max(1.0);
        let step=distance*state.log_zoom.exp()*rate*dt/norm;
        let limit=(distance*10.0).clamp(0.01,100000.0);
        // Fine lateral movement for the character viewer only.
        // Match the height control's rate and slow-frame step cap.
        let lateral_step=distance*state.log_zoom.exp()*0.13*dt.min(0.0333333333)/norm;
        state.pan[0]=(state.pan[0]-x*sy*lateral_step-y*cy*step).clamp(-limit,limit);
        state.pan[1]=(state.pan[1]+x*cy*lateral_step-y*sy*step).clamp(-limit,limit);
        // Fine independent height control, scaled to one fifth of
        // horizontal movement. Limit each height step during slow frames.
        let height_step=distance*state.log_zoom.exp()*0.13*dt.min(0.0333333333);
        state.pan[2]=(state.pan[2]+z*height_step).clamp(-limit,limit);
    }
    let moved=state.yaw!=0.0 || state.pitch!=0.0 || state.log_zoom!=0.0 || state.pan!=[0.0;3];
    if moved || (!preserve_framing && (normalize_pitch || state.focus.is_some())) {
        let (pos_out,target_out)=if preserve_framing{
            // Bounds can include long weapons and accessories. Do NOT
            // replace the original target with their geometric center.
            // Instead orbit the entire original view around that point,
            // keeping its optical axis and lens shift at rest. Zoom
            // scales both offsets so the pivot stays in the same place.
            let turn=(native_pitch+state.pitch).clamp(-pole,pole)-native_pitch;
            let zoom=state.log_zoom.exp();
            let po=preview_orbit_vector(std::array::from_fn(|i|p[i]-focus[i]),state.yaw,turn,base_yaw);
            let to=preview_orbit_vector(std::array::from_fn(|i|t[i]-focus[i]),state.yaw,turn,base_yaw);
            (std::array::from_fn(|i|focus[i]+state.pan[i]+po[i]*zoom),
             std::array::from_fn(|i|focus[i]+state.pan[i]+to[i]*zoom))
        }else{
            // Preserve the established animal view and controls.
            let radius=distance*state.log_zoom.exp();
            let (sy,cy)=(base_yaw+state.yaw).sin_cos();
            let (sp,cp)=(base_pitch+state.pitch).clamp(-pole,pole).sin_cos();
            let target_out=std::array::from_fn(|i| focus[i]+state.pan[i]);
            let offset=[radius*cp*cy,radius*cp*sy,radius*sp];
            let pos_out=std::array::from_fn(|i| target_out[i]+offset[i]);
            (pos_out,target_out)
        };
        if !pos_out.iter().chain(target_out.iter()).all(|v| v.is_finite()) { return None; }
        // Camera.update first copies follow.pos/target from
        // the portrait prefab. Suppress that copy before refreshing.
        // Leave the native camera alone if the typed follow guard
        // cannot be acquired.
        if let Some(follow)=PreviewFollowGuard::begin(api,camera) {
            camp_write_vector(api,target,keys,target_out);
            camp_write_vector(api,pos,keys,pos_out);
            unsafe { refresh(camera); }
            drop(follow);
            state.applied=Some(CampApplied {
                pos:pos as usize,target:target as usize,base_pos:p,base_target:t,
                written_pos:pos_out,written_target:target_out,
            });
        } else if !PREVIEW_CAMERA_FAILED.with(|s|s.replace(true)) {
            log_line("F6/F7 freecam: camera follow guard unavailable; native camera retained");
        }
    }
    PREVIEW_FREECAM.with(|s| s.set(state));
    Some(())
}
fn update_preview_freecam(game: *mut VDynamic, dt: f64, page_masked:bool) {
    if !large_preview_visible() {
        PREVIEW_FREECAM.with(|s| s.set(PreviewFreecam::default()));
        return;
    }
    let Ok(api)=resolve_hashlink() else { return; };
    let Some(layout)=LARGE_PREVIEW_LAYOUT.with(|s| s.get()) else { return; };
    for window in preview_windows(api,game) {
        if window as usize==layout.window {
            if apply_preview_freecam(api,window,dt,page_masked).is_none() {
                if !PREVIEW_CAMERA_FAILED.with(|s|s.replace(true)) {
                    log_line("F6 freecam: camera or vector fields unavailable");
                }
            }
            break;
        }
    }
}

// h2d.Bitmap.draw (17744) uses the tile's native dimensions unless
// its nullable width/height properties are set. In that case it
// computes a temporary rectangle, preserving aspect if only one
// override is supplied. Mirror exactly that sizing calculation.
fn preview_bitmap_dimension(api: &HashLinkApi, obj: *mut VDynamic, name: &str) -> Option<Option<f64>> {
    let key=hash(api,name);
    let ty=lookup_field_type(unsafe { (*obj).t },key,name)?;
    if unsafe { (*ty).kind }!=19 { return None; }
    let raw=unsafe { (api.dyn_getp)(obj,key,ty) };
    if raw.is_null() { return Some(None); }
    let value=unsafe { (api.dyn_getd)(obj,key) };
    if !value.is_finite() || value<=0.0 { return None; }
    Some(Some(value))
}
struct PreviewBitmapMatrixScope {
    api: &'static HashLinkApi,
    bitmap: *mut VDynamic,
    keys: [i32;6],
    original: [f64;6],
}
impl Drop for PreviewBitmapMatrixScope {
    fn drop(&mut self) {
        for (key,value) in self.keys.into_iter().zip(self.original) {
            write_number_field(self.api,self.bitmap,key,value);
        }
    }
}
fn preview_background_matrix(bg:*mut VDynamic)->Option<PreviewBitmapMatrixScope>{
    let draw=LARGE_PREVIEW_DRAW.with(|s|s.get())?;
    let api=resolve_hashlink().ok()?;
    if bg.is_null() || !type_inherits_named(unsafe{(*bg).t},"h2d.ScaleGrid"){return None;}
    let w=preview_number(api,bg,"width")?;
    let h=preview_number(api,bg,"height")?;
    if w<=0.0||h<=0.0{return None;}
    let [x,y,vw,vh]=draw.rect;
    let names=["matA","matB","matC","matD","absX","absY"];
    let keys=names.map(|name|hash(api,name));
    let original=[
        preview_number(api,bg,names[0])?,preview_number(api,bg,names[1])?,
        preview_number(api,bg,names[2])?,preview_number(api,bg,names[3])?,
        preview_number(api,bg,names[4])?,preview_number(api,bg,names[5])?,
    ];
    let matrix=[vw/w,0.0,0.0,vh/h,x,y];
    if !matrix.iter().all(|v|v.is_finite()){return None;}
    let scope=PreviewBitmapMatrixScope{api,bitmap:bg,keys,original};
    for (key,value) in keys.into_iter().zip(matrix){
        write_number_field(api,bg,key,value);
    }
    Some(scope)
}
fn preview_bitmap_matrix(bitmap: *mut VDynamic) -> Option<PreviewBitmapMatrixScope> {
    let draw=LARGE_PREVIEW_DRAW.with(|s|s.get())?;
    if bitmap.is_null() || draw.display!=bitmap as usize { return None; }
    let api=resolve_hashlink().ok()?;
    if !type_inherits_named(unsafe { (*bitmap).t },"h2d.Bitmap") { return None; }
    let tile=dyn_get_object(api,bitmap,hash(api,"tile"),"tile")?;
    if !type_inherits_named(unsafe { (*tile).t },"h2d.Tile") { return None; }
    let tw=preview_number(api,tile,"width")?;
    let th=preview_number(api,tile,"height")?;
    let dx=preview_number(api,tile,"dx")?;
    let dy=preview_number(api,tile,"dy")?;
    if tw<=0.0 || th<=0.0 { return None; }
    let w=preview_bitmap_dimension(api,bitmap,"width")?;
    let h=preview_bitmap_dimension(api,bitmap,"height")?;
    let bw=w.unwrap_or_else(|| h.map_or(tw,|h|tw*h/th));
    let bh=h.unwrap_or_else(|| w.map_or(th,|w|th*w/tw));
    if bw<=0.0 || bh<=0.0 { return None; }
    // Fit the actual render texture aspect inside the intended viewport.
    // The local bitmap may have different width and height overrides;
    // compensate for those rather than stretching the 3D image.
    let [x,y,vw,vh]=draw.rect;
    let fit=(vw/tw).min(vh/th);
    let dw=tw*fit;
    let dh=th*fit;
    let sx=dw/bw;
    let sy=dh/bh;
    let names=["matA","matB","matC","matD","absX","absY"];
    let keys=names.map(|name|hash(api,name));
    let original=[
        preview_number(api,bitmap,names[0])?,preview_number(api,bitmap,names[1])?,
        preview_number(api,bitmap,names[2])?,preview_number(api,bitmap,names[3])?,
        preview_number(api,bitmap,names[4])?,preview_number(api,bitmap,names[5])?,
    ];
    let matrix=[sx,0.0,0.0,sy,x+(vw-dw)*0.5-dx*sx,y+(vh-dh)*0.5-dy*sy];
    if !matrix.iter().all(|v|v.is_finite()) { return None; }
    let scope=PreviewBitmapMatrixScope{api,bitmap,keys,original};
    for (key,value) in keys.into_iter().zip(matrix) {
        write_number_field(api,bitmap,key,value);
    }
    if !LARGE_PREVIEW_DRAW_LOGGED.with(|s|s.replace(true)) {
        log_line(&format!("F6 bitmap draw: tile={tw}x{th} overrides={w:?}/{h:?} actual={bw}x{bh} viewport={:?} matrix={matrix:?}",draw.rect));
    }
    Some(scope)
}

// Only the selected portrait's existing ScaleGrid is composited
// several times. Its native texture and frame stay intact, while the
// underlying world becomes much less visible. No shared texture edits.
static ORIGINAL_PREVIEW_BACKGROUND_DRAW: AtomicIsize=AtomicIsize::new(0);
static ORIGINAL_PREVIEW_SCENE_DRAW: AtomicIsize=AtomicIsize::new(0);
static ORIGINAL_PREVIEW_SCENE_RENDER: AtomicIsize=AtomicIsize::new(0);
static PREVIEW_RENDER_SCOPE_LOGGED: AtomicBool=AtomicBool::new(false);
fn ensure_preview_render_hooks(api: &HashLinkApi) -> Result<(),String> {
    let rt=find_runtime_context(api)?;
    let mut errors=Vec::new();
    if ORIGINAL_PREVIEW_BACKGROUND_DRAW.load(Ordering::Acquire)==0 {
        let result=find_method_site_from_metadata(&rt,"h2d.ScaleGrid","draw")
            .ok_or_else(||"ScaleGrid.draw not found".to_string())
            .and_then(|site|install_checked_map_detour(site.start,preview_background_draw as *const c_void,&ORIGINAL_PREVIEW_BACKGROUND_DRAW));
        match result {
            Ok(())=>log_line("F6: installed isolated portrait background draw hook"),
            Err(e)=>errors.push(e),
        }
    }
    if ORIGINAL_PREVIEW_SCENE_DRAW.load(Ordering::Acquire)==0
        && ORIGINAL_PREVIEW_SCENE_RENDER.load(Ordering::Acquire)==0 {
        // Prefer the dedicated 2D preview draw method. If its entry
        // cannot be safely relocated, use the actual 3D render method
        // with an exact scene identity guard. Never install both.
        let result=find_method_site_from_metadata(&rt,"ui.comp.Scene","draw")
            .ok_or_else(||"ui.comp.Scene.draw not found".to_string())
            .and_then(|site|install_checked_map_detour(site.start,preview_scene_draw as *const c_void,&ORIGINAL_PREVIEW_SCENE_DRAW));
        match result {
            Ok(())=>log_line("F6/F7: installed isolated preview camera draw hook"),
            Err(e)=>{
                log_line(&format!("F6/F7 preview draw hook unavailable: {e}"));
                let fallback=find_method_site_from_metadata(&rt,"h3d.scene.Scene","render")
                    .ok_or_else(||"Scene.render not found".to_string())
                    .and_then(|site|install_checked_map_detour(site.start,preview_scene_render as *const c_void,&ORIGINAL_PREVIEW_SCENE_RENDER));
                match fallback {
                    Ok(())=>log_line("F6/F7: installed guarded Scene.render fallback"),
                    Err(e)=>errors.push(e),
                }
            }
        }
    }
    if errors.is_empty(){Ok(())}else{Err(errors.join("; "))}
}
unsafe extern "system" fn preview_background_draw(bg:*mut VDynamic,ctx:*mut VDynamic) {
    let addr=ORIGINAL_PREVIEW_BACKGROUND_DRAW.load(Ordering::Acquire);
    if addr==0{return;}
    let original:FogBitmapFn=unsafe{std::mem::transmute(addr)};
    let selected=LARGE_PREVIEW_BACKGROUND.with(|s|s.get())==bg as usize && large_preview_visible();
    // Draw the background at the exact same fixed rectangle as the
    // preview texture, rather than waiting for its Flow transform.
    let scope=if selected{preview_background_matrix(bg)}else{None};
    for _ in 0..if selected{5}else{1} {unsafe{original(bg,ctx);}}
    drop(scope);
}

// Scene.render calls Camera.update again, which can restore the native
// prefab's followed pose. Reapply the calculated orbit immediately
// before rendering, temporarily suppressing only this camera's follow
// reference. Restore its exact previous pose and reference afterwards.
type PreviewDynSetP=unsafe extern "C" fn(*mut VDynamic,i32,*mut HlType,*mut c_void);
static PREVIEW_SET_P:OnceLock<PreviewDynSetP>=OnceLock::new();
fn preview_set_p()->Option<PreviewDynSetP>{
    if let Some(&v)=PREVIEW_SET_P.get(){return Some(v);}
    let module=unsafe{GetModuleHandleW(wide_nul("libhl.dll").as_ptr())};
    if module.is_null(){return None;}
    let set:PreviewDynSetP=unsafe{load_export(module,b"hl_dyn_setp\0").ok()?};
    let _=PREVIEW_SET_P.set(set);
    Some(set)
}
// Pin the temporarily detached virtual follow object in the HashLink
// GC while native camera update/render can allocate. Both GC root
// exports are present in the supplied libhl.dll. All calls are on the
// game/render thread, and the original pointer is restored by Drop.
type PreviewGcRootFn=unsafe extern "C" fn(*mut c_void);
static PREVIEW_GC_ROOT_FNS:OnceLock<(PreviewGcRootFn,PreviewGcRootFn)>=OnceLock::new();
fn preview_gc_root_fns()->Option<(PreviewGcRootFn,PreviewGcRootFn)>{
    if let Some(&v)=PREVIEW_GC_ROOT_FNS.get(){return Some(v);}
    let module=unsafe{GetModuleHandleW(wide_nul("libhl.dll").as_ptr())};
    if module.is_null(){return None;}
    let add:PreviewGcRootFn=unsafe{load_export(module,b"hl_add_root\0").ok()?};
    let remove:PreviewGcRootFn=unsafe{load_export(module,b"hl_remove_root\0").ok()?};
    let _=PREVIEW_GC_ROOT_FNS.set((add,remove));
    Some((add,remove))
}
struct PreviewFollowGuard{
    camera:*mut VDynamic,
    key:i32,
    ty:*mut HlType,
    saved:Option<Box<*mut c_void>>,
    set:PreviewDynSetP,
    remove:Option<PreviewGcRootFn>,
}
impl PreviewFollowGuard{
    fn begin(api:&HashLinkApi,camera:*mut VDynamic)->Option<Self>{
        let key=hash(api,"follow");
        let ty=lookup_field_type(unsafe{(*camera).t},key,"follow")?;
        if unsafe{(*ty).kind}!=15{return None;}
        let set=preview_set_p()?;
        let ptr=unsafe{(api.dyn_getp)(camera,key,ty)};
        let mut guard=Self{camera,key,ty,saved:None,set,remove:None};
        if !ptr.is_null(){
            let (add,remove)=preview_gc_root_fns()?;
            let mut root=Box::new(ptr);
            unsafe{add((&mut *root as *mut *mut c_void).cast());}
            guard.saved=Some(root);
            guard.remove=Some(remove);
            unsafe{set(camera,key,ty,null_mut());}
            if !unsafe{(api.dyn_getp)(camera,key,ty)}.is_null(){return None;}
        }
        Some(guard)
    }
}
impl Drop for PreviewFollowGuard{
    fn drop(&mut self){
        if let Some(mut root)=self.saved.take(){
            unsafe{(self.set)(self.camera,self.key,self.ty,*root);}
            if let Some(remove)=self.remove{
                unsafe{remove((&mut *root as *mut *mut c_void).cast());}
            }
        }
    }
}
struct PreviewScenePoseScope{
    api:&'static HashLinkApi,
    camera:*mut VDynamic,
    pos:*mut VDynamic,
    target:*mut VDynamic,
    keys:[i32;3],
    p:[f64;3],
    t:[f64;3],
    projection:Option<[f64;2]>,
    follow:Option<PreviewFollowGuard>,
    refresh:CameraMatrixUpdateFn,
}
impl Drop for PreviewScenePoseScope{
    fn drop(&mut self){
        camp_write_vector(self.api,self.pos,self.keys,self.p);
        camp_write_vector(self.api,self.target,self.keys,self.t);
        if let Some([x,y])=self.projection{
            write_number_field(self.api,self.camera,hash(self.api,"viewX"),x);
            write_number_field(self.api,self.camera,hash(self.api,"viewY"),y);
        }
        // Restore the prefab reference before regenerating its matrix.
        drop(self.follow.take());
        unsafe{(self.refresh)(self.camera);}
    }
}
fn preview_scene_pose(view:*mut VDynamic)->Option<PreviewScenePoseScope>{
    if !large_preview_visible(){return None;}
    let state=PREVIEW_FREECAM.with(|s|s.get());
    if state.view!=view as usize{return None;}
    let applied=state.applied?;
    let api=resolve_hashlink().ok()?;
    let (camera,pos,target,_)=scene_camera_vectors(api,view)?;
    if camera as usize!=state.camera || pos as usize!=applied.pos || target as usize!=applied.target{return None;}
    let keys=camp_vector_keys(api,pos,target)?;
    let refresh=preview_camera_update_fn(api)?;
    let p=camp_read_vector(api,pos,keys);
    let t=camp_read_vector(api,target,keys);
    let projection=if state.humanoid==Some(false) && state.focus.is_some(){
        preview_number(api,camera,"viewX").zip(preview_number(api,camera,"viewY")).map(|(x,y)|[x,y])
    }else{None};
    let follow=PreviewFollowGuard::begin(api,camera)?;
    let scope=PreviewScenePoseScope{api,camera,pos,target,keys,p,t,projection,follow:Some(follow),refresh};
    if scope.projection.is_some(){
        // Authored off-axis projection can displace an otherwise
        // correctly centered model. Center only the custom view.
        write_number_field(api,camera,hash(api,"viewX"),0.0);
        write_number_field(api,camera,hash(api,"viewY"),0.0);
    }
    camp_write_vector(api,pos,keys,applied.written_pos);
    camp_write_vector(api,target,keys,applied.written_target);
    unsafe{refresh(camera);}
    if !PREVIEW_RENDER_SCOPE_LOGGED.swap(true,Ordering::Relaxed){
        log_line(&format!("F6/F7 render scope active: focus={:?}, camera={:?}, target={:?}, projection={projection:?}",
            state.focus,camp_read_vector(api,pos,keys),camp_read_vector(api,target,keys)));
    }
    Some(scope)
}
unsafe extern "system" fn preview_scene_draw(view:*mut VDynamic,ctx:*mut VDynamic){
    let addr=ORIGINAL_PREVIEW_SCENE_DRAW.load(Ordering::Acquire);
    if addr==0{return;}
    let original:FogBitmapFn=unsafe{std::mem::transmute(addr)};
    let scope=preview_scene_pose(view);
    unsafe{original(view,ctx);}
    drop(scope);
}
unsafe extern "system" fn preview_scene_render(scene:*mut VDynamic,engine:*mut VDynamic){
    let addr=ORIGINAL_PREVIEW_SCENE_RENDER.load(Ordering::Acquire);
    if addr==0{return;}
    let original:FogBitmapFn=unsafe{std::mem::transmute(addr)};
    let scope=(||{
        if !large_preview_visible(){return None;}
        let state=PREVIEW_FREECAM.with(|s|s.get());
        if state.view==0||state.applied.is_none(){return None;}
        let api=resolve_hashlink().ok()?;
        let view=state.view as *mut VDynamic;
        let live_scene=dyn_get_object(api,view,hash(api,"s3d"),"s3d")?;
        if live_scene!=scene{return None;}
        preview_scene_pose(view)
    })();
    unsafe{original(scene,engine);}
    drop(scope);
}

fn push_battle_extra(out: &mut Vec<BattleExtraId>, battle: *mut VDynamic,
    owner: *mut VDynamic, obj: *mut VDynamic, kind: BattleExtraKind) {
    if !out.iter().any(|id| id.object == obj as usize) {
        out.push(BattleExtraId { battle: battle as usize, owner: owner as usize, object: obj as usize, kind });
    }
}
fn collect_battle_warning_zone(api: &HashLinkApi, battle: *mut VDynamic,
    zone: *mut VDynamic, out: &mut Vec<BattleExtraId>) {
    if zone.is_null() { return; }
    let ty = unsafe { (*zone).t };
    // These are the indicator meshes for attack areas and polygon
    // warning outlines. Do not hide GridZone fire/poison/weather FX.
    if !type_inherits_named(ty, "battle.skill.ZoneView")
        && !type_inherits_named(ty, "battle.skill.PolygonZone") { return; }
    let Some(obj) = dyn_get_object(api, zone, hash(api, "obj"), "obj") else { return; };
    if type_inherits_named(unsafe { (*obj).t }, "h3d.scene.Object") {
        push_battle_extra(out, battle, zone, obj, BattleExtraKind::Zone);
    }
}
fn live_battle_extra_visuals(api: &HashLinkApi, game: *mut VDynamic) -> Vec<BattleExtraId> {
    let mut out = Vec::new();
    let Some(battle) = active_battle(api, game) else { return out; };
    let mut ui_owners = vec![battle];
    for name in ["ui", "globalUI"] {
        if let Some(ui) = dyn_get_object(api, game, hash(api, name), name) {
            if type_inherits_named(unsafe { (*ui).t }, "ui.BaseUI") { ui_owners.push(ui); }
        }
    }
    for ui in ui_owners {
        for window in battle_visual_array(api, ui, "windows") {
            let ty = unsafe { (*window).t };
            let kind = if type_inherits_named(ty, "ui.battlemode.GroupPassive") {
                BattleExtraKind::Passive
            } else if type_inherits_named(ty, "ui.battlemode.BattleObjectives") {
                BattleExtraKind::Objectives
            } else { continue; };
            push_battle_extra(&mut out, battle, window, window, kind);
        }
    }
    if let Some(state) = dyn_get_object(api, battle, hash(api, "state"), "state") {
        if type_inherits_named(unsafe { (*state).t }, "battle.State") {
            for aoe in battle_visual_array(api, state, "activeAoEs") {
                if !type_inherits_named(unsafe { (*aoe).t }, "battle.skill.AreaEffect") { continue; }
                if let Some(zone) = dyn_get_object(api, aoe, hash(api, "zone"), "zone") {
                    collect_battle_warning_zone(api, battle, zone, &mut out);
                }
            }
        }
    }
    for zone in battle_visual_array(api, battle, "statesToUpdate") {
        collect_battle_warning_zone(api, battle, zone, &mut out);
    }
    for range in battle_visual_array(api, battle, "ranges") {
        if type_inherits_named(unsafe { (*range).t }, "h3d.scene.Graphics") {
            push_battle_extra(&mut out, battle, range, range, BattleExtraKind::Range);
        }
    }
    out
}
fn set_battle_extra_visible(api: &HashLinkApi, id: BattleExtraId, visible: bool) -> bool {
    let obj = id.object as *mut VDynamic;
    match id.kind {
        BattleExtraKind::Zone | BattleExtraKind::Range => set_slot_model_visible(api, obj, visible),
        BattleExtraKind::Passive | BattleExtraKind::Objectives => {
            let key = hash(api, "visible");
            let Some(ty) = lookup_field_type(unsafe { (*obj).t }, key, "visible") else { return false; };
            if unsafe { (*ty).kind } != 7 { return false; }
            let old = unsafe { (api.dyn_geti)(obj, key, ty) } != 0;
            if old == visible { return false; }
            // Direct presentation flag avoids LayerElement's focus side effects.
            unsafe { (api.dyn_seti)(obj, key, ty, if visible { 1 } else { 0 }); }
            true
        }
    }
}
fn restore_battle_extra_visuals(game: *mut VDynamic) {
    let hidden = BATTLE_EXTRA_HIDDEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if hidden.is_empty() { return; }
    let Ok(api) = resolve_hashlink() else { return; };
    for id in live_battle_extra_visuals(api, game) {
        if hidden.contains(&id) { set_battle_extra_visible(api, id, true); }
    }
}
fn hide_battle_extra_visuals(game: *mut VDynamic) {
    let Ok(api) = resolve_hashlink() else { return; };
    let mut hidden = Vec::new();
    for id in live_battle_extra_visuals(api, game) {
        if set_battle_extra_visible(api, id, false) {
            let (bit, label) = match id.kind {
                BattleExtraKind::Passive => (1, "GroupPassive"),
                BattleExtraKind::Objectives => (2, "BattleObjectives"),
                BattleExtraKind::Zone => (4, "warning zone model"),
                BattleExtraKind::Range => (8, "range graphics"),
            };
            if BATTLE_EXTRA_LOGGED.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                log_line(&format!("Photo Mode: hidden battle {label}"));
            }
            hidden.push(id);
        }
    }
    BATTLE_EXTRA_HIDDEN.with(|s| *s.borrow_mut() = hidden);
}
