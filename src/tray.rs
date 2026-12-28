//! The tray has its own message pump so a native menu never stalls playback or egui.
use super::NavPage;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicIsize, Ordering},
        mpsc, Arc,
    },
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub(super) struct Tray {
    window: Arc<AtomicIsize>,
    pages: mpsc::Receiver<NavPage>,
}

impl Tray {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, pages) = mpsc::channel();
        let window = Arc::new(AtomicIsize::new(0));
        if let Ok(RawWindowHandle::Win32(handle)) = cc.window_handle().map(|h| h.as_raw()) {
            let owner = handle.hwnd.get();
            let ctx = cc.egui_ctx.clone();
            let shared = window.clone();
            let _ = std::thread::Builder::new()
                .name("TaigaRS tray".into())
                .spawn(move || {
                    // The pump owns every resource except eframe's window, which is
                    // only used for asynchronous show, minimize and close commands.
                    unsafe {
                        pump(owner as HWND, shared, tx, ctx);
                    }
                });
        }
        Self { window, pages }
    }
    pub(super) fn navigation(&self) -> Option<NavPage> {
        self.pages.try_iter().last()
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        // -1 also cancels startup if the app closes before CreateWindowEx returns.
        let handle = self.window.swap(-1, Ordering::AcqRel);
        if handle != 0 && handle != -1 {
            let window = handle as HWND;
            let id = icon_data(window);
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &id);
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
    }
}

const CALLBACK: u32 = WM_APP + 1;
const RECREATE: u32 = WM_APP + 2;
const DISPATCH: u32 = WM_APP + 3;
thread_local! {static TASKBAR_CREATED:Cell<u32>=const{Cell::new(0)};}
unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Normalize sent and posted notifications before handling menus outside the callback.
    if message == CALLBACK {
        PostMessageW(window, DISPATCH, w, l);
        return 0;
    }
    if message != 0 && TASKBAR_CREATED.with(|id| id.get() == message) {
        PostMessageW(window, RECREATE, 0, 0);
        return 0;
    }
    if message == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(window, message, w, l)
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

unsafe fn menu(window: HWND) -> i32 {
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 {
        return 0;
    }
    let popup = CreatePopupMenu();
    if popup.is_null() {
        return 0;
    }
    AppendMenuW(popup, MF_STRING, 1, w!("Show TaigaRS"));
    AppendMenuW(popup, MF_STRING, 2, w!("Anime List"));
    AppendMenuW(popup, MF_STRING, 3, w!("Now Playing"));
    AppendMenuW(popup, MF_STRING, 4, w!("Minimize"));
    AppendMenuW(popup, MF_SEPARATOR, 0, null());
    AppendMenuW(popup, MF_STRING, 5, w!("Quit TaigaRS"));
    SetForegroundWindow(window);
    let action = TrackPopupMenu(
        popup,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
        point.x,
        point.y,
        0,
        window,
        null(),
    );
    PostMessageW(window, WM_NULL, 0, 0);
    DestroyMenu(popup);
    action
}

unsafe fn pump(
    owner: HWND,
    shared: Arc<AtomicIsize>,
    tx: mpsc::Sender<NavPage>,
    ctx: egui::Context,
) {
    let module = GetModuleHandleW(null());
    let class = w!("TaigaRS.Tray");
    let wc = WNDCLASSW {
        hInstance: module,
        lpszClassName: class,
        lpfnWndProc: Some(procedure),
        ..Default::default()
    };
    TASKBAR_CREATED.with(|id| id.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
    if RegisterClassW(&wc) == 0 {
        return;
    }
    let window = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class,
        class,
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        module,
        null(),
    );
    if window.is_null() {
        UnregisterClassW(class, module);
        return;
    }
    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    data.uCallbackMessage = CALLBACK;
    let mut tip = [0u16; 128];
    for (out, ch) in tip
        .iter_mut()
        .zip("TaigaRS  ·  Right-click for controls".encode_utf16())
    {
        *out = ch;
    }
    data.szTip = tip;
    // Resource 1 is generated from the user's icon by build.rs / winresource.
    data.hIcon = LoadImageW(
        module,
        1usize as *const u16,
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_SHARED,
    );
    if data.hIcon.is_null() {
        data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    if shared
        .compare_exchange(0, window as isize, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        Shell_NotifyIconW(NIM_ADD, &data);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd == window && msg.message == RECREATE {
                Shell_NotifyIconW(NIM_ADD, &data);
            } else if msg.hwnd == window && msg.message == DISPATCH {
                let command = match msg.lParam as u32 {
                    WM_LBUTTONUP => 1,
                    WM_RBUTTONUP => menu(window),
                    _ => 0,
                };
                if shared.load(Ordering::Acquire) == -1 {
                    break;
                }
                match command {
                    1..=3 => {
                        if command == 2 {
                            let _ = tx.send(NavPage::AnimeList);
                        }
                        if command == 3 {
                            let _ = tx.send(NavPage::NowPlaying);
                        }
                        if IsIconic(owner) != 0 {
                            ShowWindowAsync(owner, SW_RESTORE);
                        }
                        SetForegroundWindow(owner);
                        ctx.request_repaint();
                    }
                    4 => {
                        ShowWindowAsync(owner, SW_MINIMIZE);
                    }
                    5 => {
                        PostMessageW(owner, WM_CLOSE, 0, 0);
                    }
                    _ => {}
                }
            } else {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        shared.store(-1, Ordering::Release);
        Shell_NotifyIconW(NIM_DELETE, &data);
    }
    if IsWindow(window) != 0 {
        DestroyWindow(window);
    }
    UnregisterClassW(class, module);
}
