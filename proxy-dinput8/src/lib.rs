use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::OnceLock;

use runtime_core::start_runtime;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{BOOL, HINSTANCE, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    DisableThreadLibraryCalls, GetProcAddress, LoadLibraryW,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};

const E_FAIL: i32 = 0x8000_4005u32 as i32;

static REAL_DINPUT8: OnceLock<Result<RealDInput8, String>> = OnceLock::new();

type DirectInput8CreateFn =
    unsafe extern "system" fn(HINSTANCE, u32, *const GUID, *mut *mut c_void, *mut c_void) -> i32;
type DllCanUnloadNowFn = unsafe extern "system" fn() -> i32;
type DllGetClassObjectFn =
    unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> i32;
type DllRegisterServerFn = unsafe extern "system" fn() -> i32;
type DllUnregisterServerFn = unsafe extern "system" fn() -> i32;
type GetdfDIJoystickFn = unsafe extern "system" fn() -> *const c_void;

struct RealDInput8 {
    _module: usize,
    direct_input_8_create: DirectInput8CreateFn,
    dll_can_unload_now: DllCanUnloadNowFn,
    dll_get_class_object: DllGetClassObjectFn,
    dll_register_server: DllRegisterServerFn,
    dll_unregister_server: DllUnregisterServerFn,
    getdf_di_joystick: GetdfDIJoystickFn,
}

#[no_mangle]
/// # Safety
///
/// Windows calls this entrypoint while the loader lock is held. The proxy only
/// performs minimal setup here and starts the embedded runtime bootstrap.
pub unsafe extern "system" fn DllMain(instance: HINSTANCE, reason: u32, _: *mut c_void) -> BOOL {
    match reason {
        DLL_PROCESS_ATTACH => {
            DisableThreadLibraryCalls(instance);
            unsafe {
                start_runtime(instance);
            }
        }
        DLL_PROCESS_DETACH => {}
        _ => {}
    }
    1
}

#[no_mangle]
/// # Safety
///
/// This forwards the process call into the real system `dinput8.dll` export and
/// assumes the caller provides valid DirectInput arguments per the Windows API.
pub unsafe extern "system" fn DirectInput8Create(
    hinst: HINSTANCE,
    version: u32,
    riid: *const GUID,
    out: *mut *mut c_void,
    outer: *mut c_void,
) -> i32 {
    match real_dinput8() {
        Ok(real) => (real.direct_input_8_create)(hinst, version, riid, out, outer),
        Err(code) => code,
    }
}

#[no_mangle]
/// # Safety
///
/// This forwards directly to the real system `dinput8.dll` export.
pub unsafe extern "system" fn DllCanUnloadNow() -> i32 {
    match real_dinput8() {
        Ok(real) => (real.dll_can_unload_now)(),
        Err(code) => code,
    }
}

#[no_mangle]
/// # Safety
///
/// This forwards the process call into the real system `dinput8.dll` export and
/// assumes the caller provides valid COM class/object pointers per the Windows API.
pub unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    riid: *const GUID,
    out: *mut *mut c_void,
) -> i32 {
    match real_dinput8() {
        Ok(real) => (real.dll_get_class_object)(clsid, riid, out),
        Err(code) => code,
    }
}

#[no_mangle]
/// # Safety
///
/// This forwards directly to the real system `dinput8.dll` export.
pub unsafe extern "system" fn DllRegisterServer() -> i32 {
    match real_dinput8() {
        Ok(real) => (real.dll_register_server)(),
        Err(code) => code,
    }
}

#[no_mangle]
/// # Safety
///
/// This forwards directly to the real system `dinput8.dll` export.
pub unsafe extern "system" fn DllUnregisterServer() -> i32 {
    match real_dinput8() {
        Ok(real) => (real.dll_unregister_server)(),
        Err(code) => code,
    }
}

#[no_mangle]
/// # Safety
///
/// This forwards directly to the real system `dinput8.dll` export.
pub unsafe extern "system" fn GetdfDIJoystick() -> *const c_void {
    match real_dinput8() {
        Ok(real) => (real.getdf_di_joystick)(),
        Err(_) => null(),
    }
}

fn real_dinput8() -> Result<&'static RealDInput8, i32> {
    match REAL_DINPUT8.get_or_init(load_real_dinput8) {
        Ok(real) => Ok(real),
        Err(_) => Err(E_FAIL),
    }
}

fn load_real_dinput8() -> Result<RealDInput8, String> {
    let system_path = system_dinput8_path()?;
    let wide = wide_nul(system_path.as_os_str().encode_wide());
    let module = unsafe { LoadLibraryW(wide.as_ptr()) };
    if module.is_null() {
        return Err(format!("LoadLibraryW failed for {}", system_path.display()));
    }

    Ok(RealDInput8 {
        _module: module as usize,
        direct_input_8_create: load_export_direct_input_8_create(module)?,
        dll_can_unload_now: load_export_dll_can_unload_now(module)?,
        dll_get_class_object: load_export_dll_get_class_object(module)?,
        dll_register_server: load_export_dll_register_server(module)?,
        dll_unregister_server: load_export_dll_unregister_server(module)?,
        getdf_di_joystick: load_export_getdf_di_joystick(module)?,
    })
}

fn system_dinput8_path() -> Result<PathBuf, String> {
    let mut buf = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 || len >= buf.len() {
        return Err("GetSystemDirectoryW failed".to_string());
    }
    Ok(Path::new(&OsString::from_wide(&buf[..len])).join("dinput8.dll"))
}

fn load_proc(
    module: HMODULE,
    name: &std::ffi::CStr,
) -> Result<unsafe extern "system" fn() -> isize, String> {
    unsafe { GetProcAddress(module, name.as_ptr() as *const u8) }
        .ok_or_else(|| format!("Missing export {}", name.to_string_lossy()))
}

fn load_export_direct_input_8_create(module: HMODULE) -> Result<DirectInput8CreateFn, String> {
    let ptr = load_proc(module, c"DirectInput8Create")?;
    Ok(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, DirectInput8CreateFn>(ptr)
    })
}

fn load_export_dll_can_unload_now(module: HMODULE) -> Result<DllCanUnloadNowFn, String> {
    let ptr = load_proc(module, c"DllCanUnloadNow")?;
    Ok(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, DllCanUnloadNowFn>(ptr)
    })
}

fn load_export_dll_get_class_object(module: HMODULE) -> Result<DllGetClassObjectFn, String> {
    let ptr = load_proc(module, c"DllGetClassObject")?;
    Ok(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, DllGetClassObjectFn>(ptr)
    })
}

fn load_export_dll_register_server(module: HMODULE) -> Result<DllRegisterServerFn, String> {
    let ptr = load_proc(module, c"DllRegisterServer")?;
    Ok(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, DllRegisterServerFn>(ptr)
    })
}

fn load_export_dll_unregister_server(module: HMODULE) -> Result<DllUnregisterServerFn, String> {
    let ptr = load_proc(module, c"DllUnregisterServer")?;
    Ok(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, DllUnregisterServerFn>(ptr)
    })
}

fn load_export_getdf_di_joystick(module: HMODULE) -> Result<GetdfDIJoystickFn, String> {
    let ptr = load_proc(module, c"GetdfDIJoystick")?;
    Ok(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, GetdfDIJoystickFn>(ptr)
    })
}

fn wide_nul<I>(iter: I) -> Vec<u16>
where
    I: IntoIterator<Item = u16>,
{
    iter.into_iter().chain(std::iter::once(0)).collect()
}
