use libloading::Library;
use std::ffi::c_void;
use std::mem::{size_of, transmute};

pub const GLOBAL_PROFILE_LABEL: &str = "_GLOBAL_DRIVER_PROFILE (Global)";

const NVAPI_OK: i32 = 0;
const NVAPI_END_ENUMERATION: i32 = -7;

#[repr(C)]
struct NvDrsProfile {
    version: u32,
    profile_name: [u16; 2048],
    gpu_support: u32,
    is_predefined: u32,
    num_of_apps: u32,
    num_of_settings: u32,
}

#[repr(C)]
struct NvDrsSetting {
    version: u32,
    setting_name: [u16; 2048],
    setting_id: u32,
    setting_type: i32,
    setting_location: i32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined_value: [u8; 4100],
    current_value: [u8; 4100],
}

#[repr(C)]
struct NvDrsApplicationV4 {
    version: u32,
    is_predefined: u32,
    app_name: [u16; 2048],
    user_friendly_name: [u16; 2048],
    launcher: [u16; 2048],
    file_in_folder: [u16; 2048],
    bitvector1: u32,
    command_line: [u16; 2048],
}

fn make_ver<T>(v: u32) -> u32 {
    (size_of::<T>() as u32) | (v << 16)
}

type FnQueryInterface = unsafe extern "C" fn(u32) -> *const c_void;
type FnInitialize = unsafe extern "C" fn() -> i32;
type FnGetDriverVersion = unsafe extern "C" fn(*mut u32, *mut u8) -> i32;
type FnCreateSession = unsafe extern "C" fn(*mut *mut c_void) -> i32;
type FnDestroySession = unsafe extern "C" fn(*mut c_void) -> i32;
type FnLoadSettings = unsafe extern "C" fn(*mut c_void) -> i32;
type FnSaveSettings = unsafe extern "C" fn(*mut c_void) -> i32;
type FnGetBaseProfile = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32;
type FnEnumProfiles = unsafe extern "C" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type FnGetProfileInfo = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut NvDrsProfile) -> i32;
type FnFindProfileByName = unsafe extern "C" fn(*mut c_void, *const u16, *mut *mut c_void) -> i32;
type FnFindAppByName = unsafe extern "C" fn(*mut c_void, *const u16, *mut *mut c_void, *mut NvDrsApplicationV4) -> i32;
type FnGetSetting = unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut NvDrsSetting, *mut u32) -> i32;
type FnSetSetting = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut NvDrsSetting, u32, u32) -> i32;
type FnDeleteSetting = unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> i32;
type FnRestoreProfileDefault = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32;

#[derive(Clone, Debug)]
pub struct SettingRead {
    pub value: Option<u32>,
    pub is_user_defined: bool,
}

pub struct NvApiClient {
    _lib: Library,
    session: *mut c_void,
    fn_destroy_session: FnDestroySession,
    fn_load_settings: FnLoadSettings,
    fn_save_settings: FnSaveSettings,
    fn_get_base_profile: FnGetBaseProfile,
    fn_enum_profiles: FnEnumProfiles,
    fn_get_profile_info: FnGetProfileInfo,
    fn_find_profile_by_name: FnFindProfileByName,
    fn_find_app_by_name: FnFindAppByName,
    fn_get_setting: FnGetSetting,
    fn_set_setting: FnSetSetting,
    fn_delete_setting: FnDeleteSetting,
    fn_restore_profile: FnRestoreProfileDefault,
    pub driver_version: String,
    pub driver_branch: String,
}

impl NvApiClient {
    pub fn init() -> Result<Self, String> {
        unsafe {
            let lib = Library::new("nvapi64.dll")
                .map_err(|e| format!("No se pudo cargar nvapi64.dll: {e}"))?;

            let qi: FnQueryInterface = *lib
                .get::<FnQueryInterface>(b"nvapi_QueryInterface\0")
                .map_err(|e| format!("Falta nvapi_QueryInterface: {e}"))?;

            let resolve = |id: u32, fallback: Option<u32>| -> Result<*const c_void, String> {
                let p = qi(id);
                if !p.is_null() {
                    return Ok(p);
                }
                if let Some(fb) = fallback {
                    let p2 = qi(fb);
                    if !p2.is_null() {
                        return Ok(p2);
                    }
                }
                Err(format!("No se encontró función NVAPI 0x{id:08X}"))
            };

            let fn_init: FnInitialize = transmute(resolve(0x0150E828, None)?);
            let status = fn_init();
            if status != NVAPI_OK {
                return Err(format!("NvAPI_Initialize falló ({status})"));
            }

            let fn_drv: FnGetDriverVersion = transmute(resolve(0x2926AAAD, None)?);
            let mut drv_ver: u32 = 0;
            let mut branch_buf = [0u8; 64];
            let mut driver_version = String::from("--");
            let mut driver_branch = String::new();
            if fn_drv(&mut drv_ver, branch_buf.as_mut_ptr()) == NVAPI_OK && drv_ver > 0 {
                driver_version = format!("{:.2}", (drv_ver as f64) / 100.0);
                let nul = branch_buf.iter().position(|&b| b == 0).unwrap_or(branch_buf.len());
                driver_branch = String::from_utf8_lossy(&branch_buf[..nul]).trim().to_string();
            }

            let fn_create: FnCreateSession = transmute(resolve(0x0694D52E, None)?);
            let fn_destroy: FnDestroySession = transmute(resolve(0xDAD9CFF8, None)?);
            let fn_load: FnLoadSettings = transmute(resolve(0x375DBD6B, None)?);
            let fn_save: FnSaveSettings = transmute(resolve(0xFCBC7E14, None)?);
            let fn_base: FnGetBaseProfile = transmute(resolve(0xDA8466A0, None)?);
            let fn_enum: FnEnumProfiles = transmute(resolve(0xBC371EE0, None)?);
            let fn_info: FnGetProfileInfo = transmute(resolve(0x61CD6FD6, None)?);
            let fn_find: FnFindProfileByName = transmute(resolve(0x7E4A9A0B, None)?);
            let fn_find_app: FnFindAppByName = transmute(resolve(0xEEE566B2, None)?);
            let fn_get: FnGetSetting = transmute(resolve(0xEA99498D, Some(0x73BF8338))?);
            let fn_set: FnSetSetting = transmute(resolve(0x8A2CF5F5, Some(0x577DD202))?);
            let fn_del: FnDeleteSetting = transmute(resolve(0xD20D29DF, Some(0xE4A26362))?);
            let fn_restore: FnRestoreProfileDefault = transmute(resolve(0xFA5F6134, None)?);

            let mut session: *mut c_void = std::ptr::null_mut();
            let st = fn_create(&mut session);
            if st != NVAPI_OK || session.is_null() {
                return Err(format!("DRS_CreateSession falló ({st})"));
            }

            let st_load = fn_load(session);
            if st_load != NVAPI_OK {
                fn_destroy(session);
                return Err(format!("DRS_LoadSettings falló ({st_load})"));
            }

            Ok(Self {
                _lib: lib,
                session,
                fn_destroy_session: fn_destroy,
                fn_load_settings: fn_load,
                fn_save_settings: fn_save,
                fn_get_base_profile: fn_base,
                fn_enum_profiles: fn_enum,
                fn_get_profile_info: fn_info,
                fn_find_profile_by_name: fn_find,
                fn_find_app_by_name: fn_find_app,
                fn_get_setting: fn_get,
                fn_set_setting: fn_set,
                fn_delete_setting: fn_del,
                fn_restore_profile: fn_restore,
                driver_version,
                driver_branch,
            })
        }
    }

    pub fn reload(&self) -> Result<(), String> {
        let st = unsafe { (self.fn_load_settings)(self.session) };
        if st == NVAPI_OK {
            Ok(())
        } else {
            Err(format!("DRS_LoadSettings error {st}"))
        }
    }

    pub fn list_profile_names(&self) -> Vec<String> {
        let mut names = vec![GLOBAL_PROFILE_LABEL.to_string()];
        let mut collected = Vec::with_capacity(2048);

        unsafe {
            let mut idx: u32 = 0;
            loop {
                let mut h_profile: *mut c_void = std::ptr::null_mut();
                let st = (self.fn_enum_profiles)(self.session, idx, &mut h_profile);
                if st == NVAPI_END_ENUMERATION || st != NVAPI_OK || h_profile.is_null() {
                    break;
                }
                let mut info: Box<NvDrsProfile> = Box::new(std::mem::zeroed());
                info.version = make_ver::<NvDrsProfile>(1);
                if (self.fn_get_profile_info)(self.session, h_profile, info.as_mut()) == NVAPI_OK {
                    let len = info.profile_name.iter().position(|&c| c == 0).unwrap_or(0);
                    if len > 0 {
                        let name = String::from_utf16_lossy(&info.profile_name[..len]);
                        if !name.eq_ignore_ascii_case("Base Profile") {
                            collected.push(name);
                        }
                    }
                }
                idx += 1;
            }
        }

        collected.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
        collected.dedup();
        names.extend(collected);
        names
    }

    /// Looks up the exact NVIDIA driver profile associated with an executable filename (e.g. "witcher3.exe").
    pub fn find_profile_by_exe(&self, exe_name: &str) -> Option<String> {
        unsafe {
            let mut wide: Vec<u16> = exe_name.encode_utf16().collect();
            wide.push(0);
            let mut h_profile: *mut c_void = std::ptr::null_mut();
            let mut app: Box<NvDrsApplicationV4> = Box::new(std::mem::zeroed());
            app.version = make_ver::<NvDrsApplicationV4>(4);

            let st = (self.fn_find_app_by_name)(self.session, wide.as_ptr(), &mut h_profile, app.as_mut());
            if st != NVAPI_OK || h_profile.is_null() {
                return None;
            }

            let mut info: Box<NvDrsProfile> = Box::new(std::mem::zeroed());
            info.version = make_ver::<NvDrsProfile>(1);
            if (self.fn_get_profile_info)(self.session, h_profile, info.as_mut()) == NVAPI_OK {
                let len = info.profile_name.iter().position(|&c| c == 0).unwrap_or(0);
                if len > 0 {
                    let name = String::from_utf16_lossy(&info.profile_name[..len]);
                    if !name.eq_ignore_ascii_case("Base Profile") {
                        return Some(name);
                    }
                }
            }
            None
        }
    }

    fn resolve_profile_handle(&self, profile_name: &str) -> Result<*mut c_void, String> {
        unsafe {
            let mut h_profile: *mut c_void = std::ptr::null_mut();
            if profile_name == GLOBAL_PROFILE_LABEL || profile_name.is_empty() {
                let st = (self.fn_get_base_profile)(self.session, &mut h_profile);
                if st == NVAPI_OK && !h_profile.is_null() {
                    return Ok(h_profile);
                }
                return Err(format!("DRS_GetBaseProfile error {st}"));
            }

            let mut wide: Vec<u16> = profile_name.encode_utf16().collect();
            wide.push(0);
            let st = (self.fn_find_profile_by_name)(self.session, wide.as_ptr(), &mut h_profile);
            if st == NVAPI_OK && !h_profile.is_null() {
                Ok(h_profile)
            } else {
                Err(format!("Perfil '{profile_name}' no encontrado ({st})"))
            }
        }
    }

    pub fn read_dword_setting(&self, profile_name: &str, setting_id: u32) -> SettingRead {
        let Ok(h_profile) = self.resolve_profile_handle(profile_name) else {
            return SettingRead { value: None, is_user_defined: false };
        };

        unsafe {
            let mut setting: Box<NvDrsSetting> = Box::new(std::mem::zeroed());
            setting.version = make_ver::<NvDrsSetting>(1);
            let mut x: u32 = 0;
            let st = (self.fn_get_setting)(self.session, h_profile, setting_id, setting.as_mut(), &mut x);
            if st != NVAPI_OK {
                return SettingRead { value: None, is_user_defined: false };
            }

            let val = u32::from_le_bytes([
                setting.current_value[0],
                setting.current_value[1],
                setting.current_value[2],
                setting.current_value[3],
            ]);

            // setting_location == 0 (CURRENT_PROFILE) and is_current_predefined == 0 => user-defined
            let is_user = setting.setting_location == 0 && setting.is_current_predefined == 0;
            SettingRead {
                value: Some(val),
                is_user_defined: is_user,
            }
        }
    }

    pub fn apply_dword_changes(&self, profile_name: &str, changes: &[(u32, u32)]) -> Result<(), String> {
        let h_profile = self.resolve_profile_handle(profile_name)?;

        unsafe {
            for &(setting_id, dword_val) in changes {
                let mut setting: Box<NvDrsSetting> = Box::new(std::mem::zeroed());
                setting.version = make_ver::<NvDrsSetting>(1);
                setting.setting_id = setting_id;
                setting.setting_type = 0; // NVDRS_DWORD_TYPE
                let bytes = dword_val.to_le_bytes();
                setting.current_value[0..4].copy_from_slice(&bytes);

                let st = (self.fn_set_setting)(self.session, h_profile, setting.as_mut(), 0, 0);
                if st != NVAPI_OK {
                    return Err(format!("Error al escribir 0x{setting_id:08X} (código {st})"));
                }
            }

            let st_save = (self.fn_save_settings)(self.session);
            if st_save != NVAPI_OK {
                return Err(format!("DRS_SaveSettings falló (código {st_save}). ¿Ejecutado como Admin?"));
            }
        }

        Ok(())
    }

    pub fn reset_setting(&self, profile_name: &str, setting_id: u32) -> Result<(), String> {
        let h_profile = self.resolve_profile_handle(profile_name)?;
        unsafe {
            let _ = (self.fn_delete_setting)(self.session, h_profile, setting_id);
            let st_save = (self.fn_save_settings)(self.session);
            if st_save != NVAPI_OK {
                return Err(format!("Error al guardar reset ({st_save})"));
            }
        }
        Ok(())
    }

    pub fn restore_profile_defaults(&self, profile_name: &str) -> Result<(), String> {
        let h_profile = self.resolve_profile_handle(profile_name)?;
        unsafe {
            let st = (self.fn_restore_profile)(self.session, h_profile);
            if st != NVAPI_OK {
                return Err(format!("DRS_RestoreProfileDefault falló ({st})"));
            }
            let st_save = (self.fn_save_settings)(self.session);
            if st_save != NVAPI_OK {
                return Err(format!("DRS_SaveSettings falló ({st_save})"));
            }
        }
        Ok(())
    }
}

impl Drop for NvApiClient {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                (self.fn_destroy_session)(self.session);
            }
        }
    }
}
