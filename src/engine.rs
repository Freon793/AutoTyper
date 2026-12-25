//! AutoTyper - 输入引擎
//!
//! 通过 PostMessageW 向目标窗口消息队列投递 WM_CHAR 消息，
//! 实现绕过剪贴板限制的字符级输入。

use crate::win32::{
    GetForegroundWindow, PostMessageW, SetForegroundWindow, HWND, VK_RETURN, VK_TAB, WM_CHAR,
    WM_KEYDOWN, WM_KEYUP, WPARAM,
};
use std::thread::sleep;
use std::time::Duration;

/// 消息投递失败时，进度只包含已完整投递的逻辑字符。
#[derive(Debug)]
pub struct InputError {
    pub sent: usize,
    pub cause: std::io::Error,
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "输入失败，已发送 {} 个字符（{}）", self.sent, self.cause)
    }
}

impl std::error::Error for InputError {}

/// GUI 和 CLI 都显示一位小数，最后一个字符投递成功前不显示 100%。
pub(crate) fn progress_percent(current: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else if current >= total {
        100.0
    } else {
        (100.0 * current as f32 / total as f32).min(99.9)
    }
}

/// 字符输入引擎
///
/// 通过 PostMessageW 向目标窗口逐字符发送 WM_CHAR 消息，
/// 绕过剪贴板和键盘事件拦截。
#[derive(Debug, Clone)]
pub struct InputEngine {
    /// 字符间隔（秒），默认 0.01
    pub interval: f64,
    /// 行间延迟（秒），默认 0.05
    pub line_delay: f64,
}

impl Default for InputEngine {
    fn default() -> Self {
        Self {
            interval: 0.01,
            line_delay: 0.05,
        }
    }
}

impl InputEngine {
    pub fn new(interval: f64, line_delay: f64) -> Self {
        Self {
            interval,
            line_delay,
        }
    }

    /// 向目标窗口发送单个 Unicode 字符，返回是否发送成功。
    pub fn send_char(&self, hwnd: HWND, ch: char) -> bool {
        hwnd != 0
            && ch
                .encode_utf16(&mut [0; 2])
                .iter()
                .all(|&unit| unsafe { PostMessageW(hwnd, WM_CHAR, unit as WPARAM, 1) != 0 })
    }

    /// 向目标窗口发送按键事件（KeyDown + KeyUp）。
    pub fn send_key(&self, hwnd: HWND, vk_code: u32) -> bool {
        if hwnd == 0 || unsafe { PostMessageW(hwnd, WM_KEYDOWN, vk_code as WPARAM, 1) } == 0 {
            return false;
        }
        sleep(Duration::from_millis(5));
        // 第 30、31 位表示之前按下、现在释放，避免重复翻译为字符。
        unsafe { PostMessageW(hwnd, WM_KEYUP, vk_code as WPARAM, 0xC000_0001u32 as isize) != 0 }
    }

    /// 向目标窗口逐字符输入文本，返回已发送的字符总数。
    ///
    /// - `progress`：进度回调，接收 `(已发送字符数, 总字符数)`
    /// - `cancel`：取消回调，返回 `true` 时立即中止并返回已发送字符数
    ///   （供「停止」按钮与鼠标紧急停止使用）
    pub fn type_text<F, G>(
        &self,
        hwnd: HWND,
        text: &str,
        progress: Option<G>,
        cancel: Option<F>,
    ) -> usize
    where
        F: FnMut() -> bool,
        G: FnMut(usize, usize),
    {
        self.try_type_text(hwnd, text, progress, cancel)
            .unwrap_or_else(|err| err.sent)
    }

    /// 与 type_text 共用计数规则，另将投递错误返回给 GUI 和 CLI。
    /// 成功只表示系统接收了消息，目标应用可能忽略它。
    pub fn try_type_text<F, G>(
        &self,
        hwnd: HWND,
        text: &str,
        mut progress: Option<G>,
        mut cancel: Option<F>,
    ) -> Result<usize, InputError>
    where
        F: FnMut() -> bool,
        G: FnMut(usize, usize),
    {
        if hwnd == 0 {
            return Err(InputError {
                sent: 0,
                cause: std::io::Error::new(std::io::ErrorKind::NotFound, "未找到目标窗口"),
            });
        }
        let delay = |secs| {
            Duration::try_from_secs_f64(secs).map_err(|_| InputError {
                sent: 0,
                cause: std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "输入间隔或行间延迟无效",
                ),
            })
        };
        let interval = delay(self.interval)?;
        let line_delay = delay(self.line_delay)?;
        // CRLF、CR、LF 统一按一个逻辑字符投递、计数和延时。
        let owned;
        let text: &str = if text.contains('\r') {
            owned = text.replace("\r\n", "\n").replace('\r', "\n");
            &owned
        } else {
            text
        };

        let total = text.chars().count();
        let native_edit = crate::win32::is_native_edit(hwnd);
        let mut sent = 0;
        for ch in text.chars() {
            if cancel.as_mut().is_some_and(|check| check()) {
                break;
            }
            let posted = match ch {
                '\n' if !native_edit => self.send_key(hwnd, VK_RETURN),
                '\t' if !native_edit => self.send_key(hwnd, VK_TAB),
                '\n' => self.send_char(hwnd, '\r'),
                _ => self.send_char(hwnd, ch),
            };
            if !posted {
                return Err(InputError {
                    sent,
                    cause: std::io::Error::last_os_error(),
                });
            }
            sent += 1;
            if let Some(cb) = progress.as_mut() {
                cb(sent, total);
            }
            if sent < total {
                sleep(if ch == '\n' { line_delay } else { interval });
            }
        }
        Ok(sent)
    }

    /// 获取当前前台窗口句柄
    pub fn get_foreground_window() -> HWND {
        unsafe { GetForegroundWindow() }
    }

    /// 将指定窗口设为前台
    pub fn set_foreground_window(hwnd: HWND) -> bool {
        unsafe { SetForegroundWindow(hwnd) != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    use crate::win32::TestWindow;

    #[test]
    fn target_closes_after_first_character() {
        for text in ["ab", "a\n", "a\t", "a🐱"] {
            let mut window = Some(TestWindow::new());
            let hwnd = window.as_ref().unwrap().0;
            let mut seen = vec![];
            let err = InputEngine::new(0., 0.)
                .try_type_text(
                    hwnd,
                    text,
                    Some(|i, n| {
                        seen.push((i, n));
                        drop(window.take());
                    }),
                    None::<fn() -> bool>,
                )
                .unwrap_err();
            assert_eq!(err.sent, 1);
            assert_eq!(seen, [(1, 2)]);
        }
    }

    #[test]
    fn default_values() {
        let engine = InputEngine::default();
        assert_eq!(engine.interval, 0.01);
        assert_eq!(engine.line_delay, 0.05);
    }

    #[test]
    fn custom_values() {
        let engine = InputEngine::new(0.02, 0.1);
        assert_eq!(engine.interval, 0.02);
        assert_eq!(engine.line_delay, 0.1);
    }

    #[test]
    fn types_all_chars_without_cancel() {
        let engine = InputEngine::new(0.0, 0.0);
        let sent = engine.type_text(
            TestWindow::new().0,
            "abc",
            None::<fn(usize, usize)>,
            None::<fn() -> bool>,
        );
        assert_eq!(sent, 3);
    }

    #[test]
    fn progress_callback_counts_all_chars() {
        let engine = InputEngine::new(0.0, 0.0);
        let seen = Cell::new((0usize, 0usize));
        let sent = engine.type_text(
            TestWindow::new().0,
            "abcd",
            Some(|cur: usize, total: usize| seen.set((cur, total))),
            None::<fn() -> bool>,
        );
        assert_eq!(sent, 4);
        assert_eq!(seen.get(), (4, 4));
    }

    #[test]
    fn cancel_aborts_midway() {
        let engine = InputEngine::new(0.0, 0.0);
        let calls = Cell::new(0u32);
        let sent = engine.type_text(
            TestWindow::new().0,
            "abcdefghij",
            None::<fn(usize, usize)>,
            Some(|| {
                calls.set(calls.get() + 1);
                calls.get() > 4
            }),
        );
        assert_eq!(sent, 4);
        assert!(sent < 10);
    }

    #[test]
    fn cancel_before_first_char() {
        let engine = InputEngine::new(0.0, 0.0);
        let sent = engine.type_text(
            TestWindow::new().0,
            "abcdef",
            None::<fn(usize, usize)>,
            Some(|| true),
        );
        assert_eq!(sent, 0);
    }

    #[test]
    fn multi_line_cancel_checked_before_each_character() {
        let engine = InputEngine::new(0.0, 0.0);
        let checks = Cell::new(0u32);
        let sent = engine.type_text(
            TestWindow::new().0,
            "ab\ncd",
            None::<fn(usize, usize)>,
            Some(|| {
                checks.set(checks.get() + 1);
                false
            }),
        );
        assert_eq!(sent, 5);
        assert_eq!(checks.get(), 5);
    }

    #[test]
    fn total_chars_includes_newlines() {
        // 与 Python len(text) 语义对齐：总数按全部字符（含 \n）计
        let engine = InputEngine::new(0.0, 0.0);
        let last_total = Cell::new(0usize);
        engine.type_text(
            TestWindow::new().0,
            "ab\ncd",
            Some(|_cur: usize, total: usize| last_total.set(total)),
            None::<fn() -> bool>,
        );
        assert_eq!(last_total.get(), 5);
    }

    #[test]
    fn unicode_chars_supported() {
        let engine = InputEngine::new(0.0, 0.0);
        let sent = engine.type_text(
            TestWindow::new().0,
            "你好，世界！∈∀",
            None::<fn(usize, usize)>,
            None::<fn() -> bool>,
        );
        // 8 个 Unicode 字符（含全角标点与数学符号）
        assert_eq!(sent, 8);
    }

    #[test]
    fn crlf_normalized_instead_of_typing_carriage_return() {
        // CRLF 归一化为一次换行，计一个字符。
        let engine = InputEngine::new(0.0, 0.0);
        let sent = engine.type_text(
            TestWindow::new().0,
            "ab\r\ncd",
            None::<fn(usize, usize)>,
            None::<fn() -> bool>,
        );
        assert_eq!(sent, 5);
    }

    #[test]
    fn lone_carriage_return_normalized() {
        let engine = InputEngine::new(0.0, 0.0);
        let sent = engine.type_text(
            TestWindow::new().0,
            "a\rb",
            None::<fn(usize, usize)>,
            None::<fn() -> bool>,
        );
        assert_eq!(sent, 3);
    }
}
