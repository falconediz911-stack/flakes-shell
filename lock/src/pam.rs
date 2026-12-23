//! Password check with PAM (service "flakes-lock", like the login screen).

use std::ffi::{c_char, c_int, c_void, CStr, CString};

#[repr(C)]
struct PamMessage { msg_style: c_int, msg: *const c_char }
#[repr(C)]
struct PamResponse { resp: *mut c_char, resp_retcode: c_int }
#[repr(C)]
struct PamConv { conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int, appdata: *mut c_void }

extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const PamConv, handle: *mut *mut c_void) -> c_int;
    fn pam_authenticate(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_acct_mgmt(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_setcred(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(handle: *mut c_void, status: c_int) -> c_int;
}

const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;
const PAM_REFRESH_CRED: c_int = 0x0010;

extern "C" fn conv(n: c_int, msgs: *mut *const PamMessage, resp: *mut *mut PamResponse, data: *mut c_void) -> c_int {
    unsafe {
        let password = &*(data as *const CString);
        let out = libc::calloc(n as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
        if out.is_null() { return 5; } // PAM_BUF_ERR
        for i in 0..n as usize {
            let m = &**msgs.add(i);
            if m.msg_style == PAM_PROMPT_ECHO_OFF || m.msg_style == PAM_PROMPT_ECHO_ON {
                (*out.add(i)).resp = libc::strdup(password.as_ptr());
            }
        }
        *resp = out;
    }
    0
}

/// True if `password` is right for `user`.
pub fn check(user: &str, password: &str) -> bool {
    let (Ok(service), Ok(user), Ok(pw)) = (CString::new("flakes-lock"), CString::new(user), CString::new(password)) else { return false };
    let conv = PamConv { conv, appdata: &pw as *const CString as *mut c_void };
    let mut h = std::ptr::null_mut();
    unsafe {
        if pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut h) != 0 { return false; }
        let mut r = pam_authenticate(h, 0);
        if r == 0 { r = pam_acct_mgmt(h, 0); }
        if r == 0 { pam_setcred(h, PAM_REFRESH_CRED); }
        pam_end(h, r);
        r == 0
    }
}

pub fn _unused(_: &CStr) {}
