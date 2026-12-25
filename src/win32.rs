//! 最小 Win32 API 封装
//!
//! 手写 FFI 声明（仅覆盖本项目用到的少量函数），不引入 windows crate，
//! 避免庞大的依赖树与跨版本 API 漂移。所有句柄以 isize/usize 表示，
//! 保证跨线程传递安全（HWND 本身是进程内全局有效的句柄值）。

#![allow(non_snake_case)]

use std::sync::atomic::{AtomicBool, Ordering};

/// 窗口句柄
pub type HWND = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;

// ---- 窗口消息常量 ----
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_CHAR: u32 = 0x0102;

// ---- 虚拟键码 ----
pub const VK_TAB: u32 = 0x09;
pub const VK_RETURN: u32 = 0x0D;

// ---- GetSystemMetrics 索引 ----
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[link(name = "user32")]
extern "system" {
    pub fn PostMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> i32;
    fn GetGUIThreadInfo(thread_id: u32, info: *mut GuiThreadInfo) -> i32;
    fn IsChild(parent: HWND, child: HWND) -> i32;
    fn GetClassNameW(hwnd: HWND, buf: *mut u16, len: i32) -> i32;
    pub fn GetForegroundWindow() -> HWND;
    pub fn SetForegroundWindow(hwnd: HWND) -> i32;
    pub fn GetCursorPos(point: *mut POINT) -> i32;
    pub fn GetSystemMetrics(index: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
    fn AttachConsole(process_id: u32) -> i32;
    fn GetStdHandle(n_std_handle: u32) -> isize;
    fn SetStdHandle(n_std_handle: u32, handle: isize) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sa: *const core::ffi::c_void,
        disposition: u32,
        flags: u32,
        template: *mut core::ffi::c_void,
    ) -> isize;
}

const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const OPEN_EXISTING: u32 = 3;
const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5; // (u32)(-11)
const INVALID_HANDLE_VALUE: isize = -1;
const CTRL_C_EVENT: u32 = 0;

/// Ctrl+C 是否已按下（由控制台事件处理器置位）
pub static CTRL_C_PRESSED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> i32 {
    if ctrl_type == CTRL_C_EVENT {
        CTRL_C_PRESSED.store(true, Ordering::SeqCst);
        1 // 已处理，阻止进程被直接终止
    } else {
        0
    }
}

/// 安装 Ctrl+C 处理器（幂等）。CLI 模式用它实现协作式中断。
pub fn install_ctrl_handler() {
    unsafe {
        SetConsoleCtrlHandler(Some(console_ctrl_handler), 1);
    }
}

/// 将当前进程附加到父进程的控制台，并重新绑定 stdout。
///
/// release 构建为 windows 子系统（无控制台窗口），CLI 模式需要借此
/// 把输出接到调用它的终端上。附加失败（例如双击运行）时静默跳过。
pub fn attach_parent_console() {
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
        // AttachConsole 之后必须重新打开 CONOUT$ 并覆盖标准输出句柄，
        // 否则 Rust 的 stdout 仍指向进程启动时的空句柄。
        let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
        let handle = CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            core::ptr::null(),
            OPEN_EXISTING,
            0,
            core::ptr::null_mut(),
        );
        if handle != INVALID_HANDLE_VALUE {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
            let _ = GetStdHandle(STD_OUTPUT_HANDLE);
        }
    }
}

/// 鼠标是否位于主屏幕四角（紧急停止判定）。
///
/// 与 pyautogui 的 fail-safe 行为对齐：四个角点各带少量容差。
pub fn mouse_at_screen_corner(tolerance: i32) -> bool {
    unsafe {
        let mut p = POINT::default();
        if GetCursorPos(&mut p) == 0 {
            return false;
        }
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        if w <= 0 || h <= 0 {
            return false;
        }
        [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
            .iter()
            .any(|(cx, cy)| (p.x - cx).abs() <= tolerance && (p.y - cy).abs() <= tolerance)
    }
}

/// 原生 EDIT 直接接收控制字符，避免 TranslateMessage 将回车或 Tab 排到后续文本之后。
pub(crate) fn is_native_edit(hwnd: HWND) -> bool {
    let mut buf = [0u16; 16];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    len == 4 && String::from_utf16_lossy(&buf[..4]).eq_ignore_ascii_case("edit")
}

#[repr(C)]
#[derive(Default)]
struct GuiThreadInfo {
    size: u32,
    flags: u32,
    active: HWND,
    focus: HWND,
    capture: HWND,
    menu_owner: HWND,
    move_size: HWND,
    caret: HWND,
    caret_rect: [i32; 4],
}

/// 只在倒计时结束时取一次目标。标准编辑框通常是前台窗口的子控件。
pub(crate) fn input_target() -> HWND {
    let foreground = unsafe { GetForegroundWindow() };
    let mut info = GuiThreadInfo {
        size: std::mem::size_of::<GuiThreadInfo>() as u32,
        ..Default::default()
    };
    if foreground != 0 && unsafe { GetGUIThreadInfo(0, &mut info) } != 0 {
        if info.active != foreground {
            return 0;
        }
        return choose_target(foreground, info.focus);
    }
    foreground
}

fn choose_target(foreground: HWND, focus: HWND) -> HWND {
    if foreground != 0
        && focus != 0
        && unsafe { IsChild(foreground, focus) } != 0
        && is_native_edit(focus)
    {
        focus
    } else {
        foreground
    }
}

/// 每个测试独立持有隐藏窗口，不依赖桌面焦点或空句柄的线程消息行为。
#[cfg(test)]
pub(crate) struct TestWindow(pub HWND);

#[cfg(test)]
impl TestWindow {
    pub fn new() -> Self {
        Self::create("STATIC", 0)
    }
    fn create(name: &str, parent: HWND) -> Self {
        #[link(name = "user32")]
        extern "system" {
            fn CreateWindowExW(
                ex: u32,
                class: *const u16,
                title: *const u16,
                style: u32,
                x: i32,
                y: i32,
                w: i32,
                h: i32,
                parent: HWND,
                menu: isize,
                instance: isize,
                param: *mut core::ffi::c_void,
            ) -> HWND;
        }
        let class: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                if parent == 0 { 0 } else { 0x40000000 },
                0,
                0,
                100,
                100,
                parent,
                0,
                0,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(hwnd, 0);
        Self(hwnd)
    }
}

#[cfg(test)]
impl Drop for TestWindow {
    fn drop(&mut self) {
        #[link(name = "user32")]
        extern "system" {
            fn DestroyWindow(hwnd: HWND) -> i32;
        }
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_use_an_edit_belonging_to_the_requested_window() {
        let parent = TestWindow::new();
        let other = TestWindow::new();
        let edit = TestWindow::create("EDIT", parent.0);
        assert_eq!(choose_target(parent.0, edit.0), edit.0);
        assert_eq!(choose_target(other.0, edit.0), other.0);
        assert_eq!(choose_target(parent.0, 0), parent.0);
        assert_eq!(choose_target(0, edit.0), 0);
    }
}
