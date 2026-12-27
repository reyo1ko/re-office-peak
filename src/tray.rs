//! タスクトレイ常駐。`office-peek.exe --tray` で起動したときだけ動く(オン・オフ式)。
//!
//! トレイのアイコンを左クリックすると、小さな待ち受けの窓を別のプロセスで開く
//! (窓ごとに独立したプロセスという作りは変えない)。右クリックのメニューから終了する。
//! 常駐は1つだけ。設定ファイルやレジストリには何も書かない。

use std::process::Command;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostQuitMessage, TranslateMessage,
};

/// トレイのアイコン(32px, RGBA)。build.rs が描く。
const TRAY_ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon32.rgba"));

pub fn run() {
    // 2つ目の常駐は起動しない。ミューテックスはプロセスの終了まで持ち続ける
    let name: Vec<u16> = "Local\\OfficePeekTray\0".encode_utf16().collect();
    // SAFETY: 名前は NUL 終端の UTF-16。戻り値のハンドルはプロセス終了時に OS が閉じる
    let _mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    // SAFETY: 直前の API 呼び出しの結果を読むだけ
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }

    let open = MenuItem::new("待ち受けの窓を開く", true, None);
    let quit = MenuItem::new("常駐を終了", true, None);
    let Ok(menu) = Menu::with_items(&[&open, &PredefinedMenuItem::separator(), &quit]) else {
        return;
    };
    let Ok(icon) = Icon::from_rgba(TRAY_ICON.to_vec(), 32, 32) else {
        return;
    };
    let Ok(_tray) = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("reOfficePeak(クリックで開く)")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
    else {
        return;
    };

    // トレイのアイコンへの操作は、このスレッドのメッセージとして届く
    // SAFETY: MSG はただのデータ構造なので 0 埋めで初期化できる
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: このスレッドのメッセージを受け取り、配るだけ
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                launch();
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == *open.id() {
                launch();
            } else if event.id == *quit.id() {
                // SAFETY: このスレッドのメッセージループを終わらせる
                unsafe { PostQuitMessage(0) };
            }
        }
    }
}

/// 待ち受けの窓を、別のプロセスとして開く。
fn launch() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).spawn();
    }
}
