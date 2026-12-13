//! LiWD - embedded Microsoft RDP client control.
//!
//! Hosts the MsTscAx ActiveX control (the same engine as mstsc) in a
//! child window that fills the LiWD window. IronRDP and the official
//! FreeRDP nightly build both lack the EGFX/H.264 support GNOME
//! Remote Desktop 50 requires, so they connect to a black screen.

/// MsRdpClient11NotSafeForScripting, the nonscriptable control that
/// accepts a clear-text password from native code.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const RDP_CONTROL_CLSID: &str = "{1DF7C823-B2D4-4B54-975A-F2AC5D7CF8B8}";

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::sync::Mutex;

    use windows::core::{Interface, IUnknown, GUID, HRESULT, PCWSTR};
    use windows::Win32::Foundation::VARIANT_BOOL;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::System::Com::{
        CoInitializeEx, IDispatch, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowRect, SetWindowPos, ShowWindow,
        GetSystemMetrics, HWND_TOP, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WINDOW_EX_STYLE, WS_POPUP, WS_VISIBLE, SWP_SHOWWINDOW,
    };

    use super::RDP_CONTROL_CLSID;

    /// Host window of the ActiveX control, as a raw handle value.
    static HOST_WINDOW: Mutex<Option<isize>> = Mutex::new(None);
    static ON_DISCONNECT: Mutex<Option<Box<dyn Fn() + Send + Sync>>> = Mutex::new(None);

    pub fn set_on_disconnect(callback: Box<dyn Fn() + Send + Sync>) {
        *ON_DISCONNECT.lock().unwrap_or_else(|p| p.into_inner()) = Some(callback);
    }

    type AtlAxWinInitFn = unsafe extern "system" fn() -> i32;
    type AtlAxGetControlFn =
        unsafe extern "system" fn(HWND, *mut *mut c_void) -> windows::core::HRESULT;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: PCWSTR) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }


    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn dispatch_id(dispatch: &IDispatch, name: &str) -> Result<i32, String> {
        let name_wide = wide(name);
        let names = [PCWSTR(name_wide.as_ptr())];
        let mut id = 0i32;
        unsafe {
            dispatch
                .GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, 0x0409, &mut id)
                .map_err(|err| format!("RDP control has no {name}: {err}"))?;
        }
        Ok(id)
    }

    fn invoke(
        dispatch: &IDispatch,
        name: &str,
        flags: windows::Win32::System::Com::DISPATCH_FLAGS,
        mut args: Vec<VARIANT>,
    ) -> Result<VARIANT, String> {
        let id = dispatch_id(dispatch, name)?;
        let mut named = [-3i32]; // DISPID_PROPERTYPUT
        let is_put = flags == DISPATCH_PROPERTYPUT;
        let params = DISPPARAMS {
            rgvarg: if args.is_empty() {
                std::ptr::null_mut()
            } else {
                args.as_mut_ptr()
            },
            rgdispidNamedArgs: if is_put {
                named.as_mut_ptr()
            } else {
                std::ptr::null_mut()
            },
            cArgs: args.len() as u32,
            cNamedArgs: if is_put { 1 } else { 0 },
        };
        let mut result = VARIANT::default();
        unsafe {
            dispatch
                .Invoke(
                    id,
                    &GUID::zeroed(),
                    0x0409,
                    flags,
                    &params,
                    Some(&mut result),
                    None,
                    None,
                )
                .map_err(|err| format!("RDP control {name} failed: {err}"))?;
        }
        Ok(result)
    }

    fn put_string(dispatch: &IDispatch, name: &str, value: &str) -> Result<(), String> {
        invoke(
            dispatch,
            name,
            DISPATCH_PROPERTYPUT,
            vec![VARIANT::from(value)],
        )?;
        Ok(())
    }

    fn put_i32(dispatch: &IDispatch, name: &str, value: i32) -> Result<(), String> {
        invoke(dispatch, name, DISPATCH_PROPERTYPUT, vec![VARIANT::from(value)])?;
        Ok(())
    }

    fn put_bool(dispatch: &IDispatch, name: &str, value: bool) -> Result<(), String> {
        invoke(dispatch, name, DISPATCH_PROPERTYPUT, vec![VARIANT::from(value)])?;
        Ok(())
    }

    fn advanced_settings(client: &IDispatch, name: &str) -> Result<IDispatch, String> {
        let variant = invoke(client, name, DISPATCH_PROPERTYGET, vec![])?;
        IDispatch::try_from(&variant)
            .map_err(|err| format!("RDP {name} unavailable: {err}"))
    }


    // IMsTscAxEvents sink. OnDisconnected (DISPID 4) fires on the
    // control thread when the user logs out or disconnects inside
    // Ubuntu, so the host window can be destroyed in-thread and the
    // LiWD window shows again instead of a white screen.
    #[repr(C)]
    struct EventSink {
        vtable: *const EventSinkVtable,
        refs: std::sync::atomic::AtomicU32,
        host: isize,
    }
    #[repr(C)]
    struct EventSinkVtable {
        query_interface: unsafe extern "system" fn(*mut EventSink, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut EventSink) -> u32,
        release: unsafe extern "system" fn(*mut EventSink) -> u32,
        get_type_info_count: unsafe extern "system" fn(*mut EventSink, *mut u32) -> HRESULT,
        get_type_info: unsafe extern "system" fn(*mut EventSink, u32, u32, *mut *mut c_void) -> HRESULT,
        get_ids_of_names: unsafe extern "system" fn(*mut EventSink, *const GUID, *mut *mut u16, u32, u32, *mut i32) -> HRESULT,
        invoke: unsafe extern "system" fn(*mut EventSink, i32, *const GUID, u32, u16, *mut c_void, *mut c_void, *mut c_void, *mut u32) -> HRESULT,
    }
    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn sink_qi(this: *mut EventSink, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        let iid = &*iid;
        let known = [
            GUID::from_u128(0x00000000_0000_0000_c000_000000000046),
            GUID::from_u128(0x00020400_0000_0000_c000_000000000046),
            GUID::from_u128(0x336d5562_efa8_482e_8cb3_c5c0fc7a7db6),
        ];
        if known.contains(iid) {
            *out = this as *mut c_void;
            sink_add_ref(this);
            HRESULT(0)
        } else {
            *out = std::ptr::null_mut();
            HRESULT(0x80004002u32 as i32)
        }
    }
    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn sink_add_ref(this: *mut EventSink) -> u32 {
        (*this).refs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
    }
    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn sink_release(this: *mut EventSink) -> u32 {
        let refs = (*this).refs.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) - 1;
        if refs == 0 {
            drop(Box::from_raw(this));
        }
        refs
    }
    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn sink_no_type_info(_this: *mut EventSink, count: *mut u32) -> HRESULT {
        *count = 0;
        HRESULT(0)
    }
    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn sink_get_type_info(_this: *mut EventSink, _i: u32, _l: u32, _out: *mut *mut c_void) -> HRESULT {
        HRESULT(0x80004001u32 as i32)
    }
    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn sink_get_ids(_this: *mut EventSink, _riid: *const GUID, _names: *mut *mut u16, _count: u32, _lcid: u32, _ids: *mut i32) -> HRESULT {
        HRESULT(0x80004001u32 as i32)
    }
    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe extern "system" fn sink_invoke(this: *mut EventSink, dispid: i32, _riid: *const GUID, _lcid: u32, _flags: u16, _params: *mut c_void, _result: *mut c_void, _excep: *mut c_void, _arg_err: *mut u32) -> HRESULT {
        if dispid == 4 {
            eprintln!("LiWD RDP control disconnected");
            let host = (*this).host;
            *HOST_WINDOW.lock().unwrap_or_else(|p| p.into_inner()) = None;
            let _ = DestroyWindow(HWND(host as *mut c_void));
            if let Some(callback) = ON_DISCONNECT.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
                callback();
            }
        }
        HRESULT(0)
    }
    static EVENT_SINK_VTABLE: EventSinkVtable = EventSinkVtable {
        query_interface: sink_qi,
        add_ref: sink_add_ref,
        release: sink_release,
        get_type_info_count: sink_no_type_info,
        get_type_info: sink_get_type_info,
        get_ids_of_names: sink_get_ids,
        invoke: sink_invoke,
    };

    #[allow(unsafe_op_in_unsafe_fn)]
    unsafe fn advise_disconnect(unknown: &IUnknown, host: HWND) {
        // IConnectionPointContainer::FindConnectionPoint, then
        // IConnectionPoint::Advise, through their vtables.
        let container_iid = GUID::from_u128(0xb196b284_bab4_101a_b69c_00aa00341d07);
        let mut container: *mut c_void = std::ptr::null_mut();
        if unknown.query(&container_iid, &mut container).is_err() {
            return;
        }
        let events_iid = GUID::from_u128(0x336d5562_efa8_482e_8cb3_c5c0fc7a7db6);
        let mut point: *mut c_void = std::ptr::null_mut();
        let vtable = *(container as *const *const usize);
        let find: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT =
            std::mem::transmute(*vtable.add(4));
        let release_container: unsafe extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*vtable.add(2));
        let found = find(container, &events_iid, &mut point);
        release_container(container);
        if found.is_err() || point.is_null() {
            return;
        }
        let sink = Box::into_raw(Box::new(EventSink {
            vtable: &EVENT_SINK_VTABLE,
            refs: std::sync::atomic::AtomicU32::new(1),
            host: host.0 as isize,
        }));
        let point_vtable = *(point as *const *const usize);
        let advise: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut u32) -> HRESULT =
            std::mem::transmute(*point_vtable.add(5));
        let release_point: unsafe extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*point_vtable.add(2));
        let mut cookie = 0u32;
        let _ = advise(point, sink as *mut c_void, &mut cookie);
        release_point(point);
        sink_release(sink);
    }

    pub fn open(
        parent: isize,
        server: &str,
        username: &str,
        password: &str,
        keyboard_layout: Option<&str>,
        use_credssp: bool,
    ) -> Result<(), String> {
        close();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

            let atl_name = wide("atl.dll");
            let atl = LoadLibraryW(PCWSTR(atl_name.as_ptr()));
            if atl.is_null() {
                return Err("Could not load atl.dll for the RDP control.".to_string());
            }
            let init_ptr = GetProcAddress(atl, b"AtlAxWinInit\0".as_ptr());
            let get_control_ptr = GetProcAddress(atl, b"AtlAxGetControl\0".as_ptr());
            if init_ptr.is_null() || get_control_ptr.is_null() {
                return Err("atl.dll does not export the ActiveX host functions.".to_string());
            }
            let atl_ax_win_init: AtlAxWinInitFn = std::mem::transmute(init_ptr);
            let atl_ax_get_control: AtlAxGetControlFn = std::mem::transmute(get_control_ptr);
            if atl_ax_win_init() == 0 {
                return Err("Could not initialize the ActiveX host.".to_string());
            }

            let parent_hwnd = HWND(parent as *mut c_void);
            let mut rect = RECT::default();
            let _ = GetWindowRect(parent_hwnd, &mut rect);
            let class_name = wide("AtlAxWin");
            let clsid = wide(RDP_CONTROL_CLSID);
            let host = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(clsid.as_ptr()),
                WS_POPUP | WS_VISIBLE,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                Some(parent_hwnd),
                None,
                None,
                None,
            )
            .map_err(|err| format!("Could not create the RDP control window: {err}"))?;

            let mut unknown_ptr: *mut c_void = std::ptr::null_mut();
            atl_ax_get_control(host, &mut unknown_ptr)
                .ok()
                .map_err(|err| format!("Could not get the RDP control: {err}"))?;
            if unknown_ptr.is_null() {
                let _ = DestroyWindow(host);
                return Err("The RDP control did not start.".to_string());
            }
            let unknown = IUnknown::from_raw(unknown_ptr);
            let client: IDispatch = unknown
                .cast()
                .map_err(|err| format!("RDP control has no IDispatch: {err}"))?;

            put_string(&client, "Server", server)?;
            put_string(&client, "UserName", username)?;
            // Match the control client area exactly, otherwise the
            // control shows scroll bars around the desktop.
            // FullScreen uses the whole monitor, so the desktop must
            // match the monitor size or SmartSizing letterboxes it
            // with thin black bars.
            put_i32(&client, "DesktopWidth", GetSystemMetrics(SM_CXSCREEN))?;
            put_i32(&client, "DesktopHeight", GetSystemMetrics(SM_CYSCREEN))?;

            // Each setting lives on a specific AdvancedSettings
            // interface version. GNOME Remote Desktop requires NLA
            // (CredSSP), and its certificate is self-signed.
            let advanced4 = advanced_settings(&client, "AdvancedSettings4")?;
            put_i32(&advanced4, "AuthenticationLevel", 0)?;
            let advanced6 = advanced_settings(&client, "AdvancedSettings6")?;
            put_bool(&advanced6, "EnableCredSspSupport", use_credssp)?;
            if !password.is_empty() {
                put_string(&advanced6, "ClearTextPassword", password)?;
            }
            // SmartSizing scales the desktop to the control instead of
            // showing scroll bars. FullScreen covers the Windows
            // taskbar, and DisplayConnectionBar off keeps the mstsc
            // connection bar from appearing at the top.
            let advanced2 = advanced_settings(&client, "AdvancedSettings2")?;
            put_bool(&advanced2, "SmartSizing", true)?;
            let advanced = advanced_settings(&client, "AdvancedSettings")?;
            put_bool(&advanced, "DisplayConnectionBar", false)?;
            if let Some(layout) = keyboard_layout {
                put_string(&advanced, "KeyBoardLayoutStr", layout)?;
            }
            put_bool(&client, "FullScreen", true)?;
            // IMsRdpPreferredRedirectionInfo::put_UseRedirectionServerName.
            // GNOME Remote Desktop remote login hands the client over
            // with a server redirection, which the Microsoft client
            // only follows when this is enabled, the equivalent of
            // "use redirection server name:i:1" in an .rdp file. It
            // is not exposed through IDispatch, so call it through
            // its vtable: IUnknown has three methods, put is next.
            {
                let iid = GUID::from_u128(0xfdd029f9_9574_4def_8529_64b521cccaa4);
                let mut ptr: *mut c_void = std::ptr::null_mut();
                unknown
                    .query(&iid, &mut ptr)
                    .ok()
                    .map_err(|err| format!("RDP control has no redirection info: {err}"))?;
                let vtable = *(ptr as *const *const usize);
                let put: unsafe extern "system" fn(*mut c_void, VARIANT_BOOL) -> HRESULT =
                    std::mem::transmute(*vtable.add(3));
                let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(*vtable.add(2));
                let result = put(ptr, VARIANT_BOOL::from(true));
                release(ptr);
                result
                    .ok()
                    .map_err(|err| format!("Could not enable RDSTLS redirection: {err}"))?;
            }

            *HOST_WINDOW.lock().unwrap_or_else(|p| p.into_inner()) = Some(host.0 as isize);
            advise_disconnect(&unknown, host);
            invoke(&client, "Connect", DISPATCH_METHOD, vec![])?;
            eprintln!("LiWD RDP control connected to {server}");
            let _ = ShowWindow(host, SW_SHOW);
            let _ = SetWindowPos(
                host,
                Some(HWND_TOP),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_SHOWWINDOW,
            );

            Ok(())
        }
    }

    pub fn resize(parent: isize) {
        let host = *HOST_WINDOW.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(host) = host {
            unsafe {
                let mut rect = RECT::default();
                let _ = GetWindowRect(HWND(parent as *mut c_void), &mut rect);
                let _ = SetWindowPos(
                    HWND(host as *mut c_void),
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_SHOWWINDOW,
                );
            }
        }
    }

    pub fn is_open() -> bool {
        HOST_WINDOW.lock().unwrap_or_else(|p| p.into_inner()).is_some()
    }

    pub fn close() {
        let host = HOST_WINDOW
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        if let Some(host) = host {
            unsafe {
                let _ = DestroyWindow(HWND(host as *mut c_void));
            }
        }
    }
}

/// Registers the callback fired when the RDP control disconnects.
#[cfg(target_os = "windows")]
pub fn set_on_disconnect(callback: Box<dyn Fn() + Send + Sync>) {
    imp::set_on_disconnect(callback)
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub fn set_on_disconnect(_callback: Box<dyn Fn() + Send + Sync>) {}

/// Opens the embedded RDP control filling the given parent window.
#[cfg(target_os = "windows")]
pub fn open(parent: isize, server: &str, username: &str, password: &str, keyboard_layout: Option<&str>, use_credssp: bool) -> Result<(), String> {
    imp::open(parent, server, username, password, keyboard_layout, use_credssp)
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub fn open(_parent: isize, _server: &str, _username: &str, _password: &str, _keyboard_layout: Option<&str>, _use_credssp: bool) -> Result<(), String> {
    Err("The embedded RDP control is only available on Windows.".to_string())
}

/// Resizes the embedded RDP control to fill its parent window.
#[cfg(target_os = "windows")]
pub fn resize(parent: isize) {
    imp::resize(parent)
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub fn resize(_parent: isize) {}

/// Whether the embedded RDP control window is open.
#[cfg(target_os = "windows")]
pub fn is_open() -> bool {
    imp::is_open()
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub fn is_open() -> bool {
    false
}

/// Closes the embedded RDP control, if it is open.
#[cfg(target_os = "windows")]
pub fn close() {
    imp::close()
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub fn close() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_nonscriptable_rdp_control() {
        assert_eq!(RDP_CONTROL_CLSID, "{1DF7C823-B2D4-4B54-975A-F2AC5D7CF8B8}");
    }
}
