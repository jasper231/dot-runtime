#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]
use dot_runtime_desktop::{server::Server, status};
use std::{error::Error, io, path::PathBuf};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};
enum AppEvent {
    Open,
    Expand,
    Collapse,
    ShowMain,
    Switch,
    Prefs(String, String),
    FloatReady(tao::window::WindowId),
    FloatRows(tao::window::WindowId, usize, usize),
    #[cfg(target_os = "windows")]
    NativeMinimized,
    #[cfg(target_os = "macos")]
    HoverEntered(tao::window::WindowId),
    #[cfg(target_os = "macos")]
    HoverLeft(tao::window::WindowId),
}
// AppKit owns the titlebar. Replace only this application's yellow button's
// target/action with an event-loop relay, before AppKit can miniaturize it.
// No global hooks, polling, swizzling, or replacement of Tao's delegate.
#[cfg(target_os = "macos")]
mod native_minimize {
    use super::AppEvent;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSWindow, NSWindowButton};
    use tao::{event_loop::EventLoopProxy, platform::macos::WindowExtMacOS, window::Window};

    define_class!(
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[ivars = EventLoopProxy<AppEvent>]
        pub(super) struct MinimizeTarget;

        impl MinimizeTarget {
            #[unsafe(method(drSwitchToFloating:))]
            fn switch_to_floating(&self, _sender: &AnyObject) {
                let _ = self.ivars().send_event(AppEvent::Open);
            }
        }
    );

    impl MinimizeTarget {
        pub fn new(proxy: EventLoopProxy<AppEvent>) -> Retained<Self> {
            let mtm = MainThreadMarker::new().expect("AppKit must run on the main thread");
            let this = Self::alloc(mtm).set_ivars(proxy);
            // SAFETY: NSObject has the standard init method and this instance owns its ivars.
            unsafe { msg_send![super(this), init] }
        }

        pub fn bind(&self, window: &Window) {
            // SAFETY: Tao exposes its owned NSWindow on the main thread; the borrow
            // does not outlive the Window. NSButton target is kept alive by the event loop.
            let native = unsafe { &*window.ns_window().cast::<NSWindow>() };
            if let Some(button) = native.standardWindowButton(NSWindowButton::MiniaturizeButton) {
                // SAFETY: drSwitchToFloating: is defined above with the expected action signature.
                unsafe {
                    button.setTarget(Some(self));
                    button.setAction(Some(sel!(drSwitchToFloating:)));
                }
            }
        }
    }
}
// Tracking is scoped to the edge panel's own NSView, not global mouse events.
#[cfg(target_os = "macos")]
mod native_hover {
    use super::AppEvent;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::AnyThread;
    use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSTrackingArea, NSTrackingAreaOptions, NSView, NSWindow};
    use tao::{
        event_loop::EventLoopProxy,
        platform::macos::WindowExtMacOS,
        window::{Window, WindowId},
    };

    define_class!(
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[ivars = (EventLoopProxy<AppEvent>, WindowId)]
        struct HoverTarget;
        impl HoverTarget {
            #[unsafe(method(mouseEntered:))]
            fn entered(&self, _event: &AnyObject) {
                let (proxy, id) = self.ivars();
                let _ = proxy.send_event(AppEvent::HoverEntered(*id));
            }
            #[unsafe(method(mouseExited:))]
            fn left(&self, _event: &AnyObject) {
                let (proxy, id) = self.ivars();
                let _ = proxy.send_event(AppEvent::HoverLeft(*id));
            }
        }
    );
    pub(super) struct Tracking {
        view: Retained<NSView>,
        area: Retained<NSTrackingArea>,
        _owner: Retained<HoverTarget>,
    }
    impl Tracking {
        pub fn new(window: &Window, proxy: EventLoopProxy<AppEvent>) -> Option<Self> {
            let mtm = MainThreadMarker::new()?;
            // SAFETY: this is Tao's live, app-owned NSWindow on the main thread.
            let native = unsafe { &*window.ns_window().cast::<NSWindow>() };
            let view = native.contentView()?;
            let this = HoverTarget::alloc(mtm).set_ivars((proxy, window.id()));
            let owner: Retained<HoverTarget> = unsafe { msg_send![super(this), init] };
            // SAFETY: tracking owner implements the two AppKit callbacks above and
            // stays alive until the area is removed. InVisibleRect follows view resize.
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    view.bounds(),
                    NSTrackingAreaOptions::MouseEnteredAndExited
                        | NSTrackingAreaOptions::ActiveAlways
                        | NSTrackingAreaOptions::InVisibleRect,
                    Some(&owner),
                    None,
                )
            };
            view.addTrackingArea(&area);
            Some(Self {
                view,
                area,
                _owner: owner,
            })
        }
    }
    impl Drop for Tracking {
        fn drop(&mut self) {
            self.view.removeTrackingArea(&self.area);
        }
    }
    pub fn show_without_focus(window: &Window) {
        let native = unsafe { &*window.ns_window().cast::<NSWindow>() };
        native.orderFront(None);
    }
    pub fn pointer_inside(window: &Window) -> bool {
        // One app-local pointer query only when a leave timeout expires, to reject
        // geometry-change exits during expansion. No continuous/global polling.
        let native = unsafe { &*window.ns_window().cast::<NSWindow>() };
        let p = native.mouseLocationOutsideOfEventStream();
        let size = native.frame().size;
        p.x >= 0.0 && p.y >= 0.0 && p.x < size.width && p.y < size.height
    }
}
#[cfg(any(target_os = "windows", test))]
#[derive(Debug, PartialEq, Eq)]
enum WindowsModeAction {
    None,
    OpenEdge,
    RestoreDashboard,
}
#[cfg(any(target_os = "windows", test))]
fn windows_mode_action(main_minimized: bool, has_edge: bool) -> WindowsModeAction {
    match (main_minimized, has_edge) {
        (true, false) => WindowsModeAction::OpenEdge,
        (false, true) => WindowsModeAction::RestoreDashboard,
        _ => WindowsModeAction::None,
    }
}
// Windows keeps the main HWND minimized (rather than hiding it), so its
// original taskbar button remains available. Native size/focus events reflect
// the real iconic state; no timer or global input hook is used.
#[cfg(target_os = "windows")]
mod native_windows {
    use tao::{platform::windows::WindowExtWindows, window::Window};
    #[repr(C)]
    struct Point { x: i32, y: i32 }
    #[repr(C)]
    struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn ClientToScreen(hwnd: isize, point: *mut Point) -> i32;
        fn GetClientRect(hwnd: isize, rect: *mut Rect) -> i32;
    }
    // Query only in response to ready/leave events, not on a polling loop.
    // WebView2 receives its own child-window pointer events even when the
    // nonactivating top-level edge window is not focused.
    pub fn pointer_inside(window: &Window) -> bool {
        let hwnd = window.hwnd() as isize;
        let mut p = Point { x: 0, y: 0 };
        let mut start = Point { x: 0, y: 0 };
        let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: valid HWND borrowed from the current live Tao window and
        // ABI-compatible initialized Win32 POINT/RECT structures.
        unsafe {
            if GetCursorPos(&mut p) == 0 ||
                ClientToScreen(hwnd, &mut start) == 0 ||
                GetClientRect(hwnd, &mut r) == 0 {
                return false;
            }
        }
        p.x >= start.x && p.y >= start.y &&
            (p.x as i64) < start.x as i64 + (r.right as i64 - r.left as i64) &&
            (p.y as i64) < start.y as i64 + (r.bottom as i64 - r.top as i64)
    }
    // The release executable has no console. If startup fails before the
    // dashboard is available, use a standalone, application-modal dialog.
    // Never put error strings, local paths, or other runtime data into the UI.
    pub fn show_startup_error() {
        const MB_OK: u32 = 0x0000;
        const MB_ICONERROR: u32 = 0x0010;
        let title: Vec<u16> = "Dot Runtime".encode_utf16().chain(Some(0)).collect();
        let message: Vec<u16> = concat!(
            "Dot Runtime could not start.\r\n\r\n",
            "Make sure Microsoft Edge WebView2 Runtime is installed. ",
            "If the problem persists, restart Windows and try again.\r\n\r\n",
            "Dot Runtime 无法启动。请确认已安装 Microsoft Edge WebView2 Runtime；",
            "如果问题仍然存在，请重启 Windows 后重试。"
        ).encode_utf16().chain(Some(0)).collect();
        // SAFETY: both buffers are initialized, NUL-terminated UTF-16 and
        // remain alive throughout the synchronous call. No owner HWND exists
        // at this point. The dialog is not system-modal or always-on-top.
        unsafe {
            let _ = MessageBoxW(0, message.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }
    pub fn show_main(main: &Window) {
        main.set_minimized(false);
        main.set_focus();
    }
}
#[derive(Clone, Copy)]
struct Area {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}
#[cfg(target_os = "macos")]
fn work_area(window: &Window) -> Option<Area> {
    use objc2_app_kit::NSWindow;
    use tao::platform::macos::WindowExtMacOS;
    let mon = window.current_monitor()?;
    let p = mon.position();
    let scale = mon.scale_factor();
    let native = unsafe { &*window.ns_window().cast::<NSWindow>() };
    let screen = native.screen()?;
    let frame = screen.frame();
    let visible = screen.visibleFrame();
    Some(Area {
        x: p.x + ((visible.origin.x - frame.origin.x) * scale).round() as i32,
        y: p.y
            + ((frame.origin.y + frame.size.height - visible.origin.y - visible.size.height)
                * scale)
                .round() as i32,
        w: (visible.size.width * scale).round() as u32,
        h: (visible.size.height * scale).round() as u32,
    })
}
#[cfg(target_os = "windows")]
fn work_area(window: &Window) -> Option<Area> {
    use tao::platform::windows::WindowExtWindows;
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(mon: isize, info: *mut MonitorInfo) -> i32;
    }
    let mut info: MonitorInfo = unsafe { std::mem::zeroed() };
    info.size = std::mem::size_of::<MonitorInfo>() as u32;
    if unsafe { GetMonitorInfoW(MonitorFromWindow(window.hwnd() as isize, 2), &mut info) } == 0 {
        return None;
    }
    let r = info.work;
    Some(Area {
        x: r.left,
        y: r.top,
        w: (r.right - r.left).max(0) as u32,
        h: (r.bottom - r.top).max(0) as u32,
    })
}
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn work_area(_window: &Window) -> Option<Area> {
    None
}

struct Floating {
    #[cfg(target_os = "macos")]
    _tracking: Option<native_hover::Tracking>,
    #[cfg(target_os = "macos")]
    leave_deadline: Option<std::time::Instant>,
    webview: WebView,
    window: Window,
    expanded: bool,
    rows: usize,
    dots: usize,
    left: bool,
    area: Area,
    scale: f64,
}
fn edge_bounds(
    a: Area,
    scale: f64,
    expanded: bool,
    left: bool,
    rows: usize,
    dots: usize,
) -> (u32, u32, i32, i32) {
    let h = ((if expanded {
        (142.0 + 36.0 * rows.clamp(1, 129) as f64).max(24.0 + 12.0 * dots.clamp(1, 258) as f64)
    } else {
        24.0 + 12.0 * dots.clamp(1, 258) as f64
    } * scale)
        .round() as u32)
        .min(a.h);
    let w = ((if expanded { 300.0 } else { 29.0 } * scale).round() as u32).min(a.w);
    let x = if left {
        a.x
    } else {
        a.x + a.w.saturating_sub(w) as i32
    };
    let y = a.y + a.h.saturating_sub(h) as i32 / 2;
    (w, h, x, y)
}
fn place(f: &mut Floating) {
    let (w, h, x, y) = edge_bounds(f.area, f.scale, f.expanded, f.left, f.rows, f.dots);
    f.window.set_inner_size(PhysicalSize::new(w, h));
    f.window.set_outer_position(PhysicalPosition::new(x, y));
    let _ = f.webview.evaluate_script(&format!(
        "window.drEdgeState?.({},'{}')",
        f.expanded,
        if f.left { "left" } else { "right" }
    ));
}
fn create(
    target: &EventLoopWindowTarget<AppEvent>,
    context: &mut WebContext,
    url: &str,
    proxy: tao::event_loop::EventLoopProxy<AppEvent>,
    prefs: &(String, String),
    area: Area,
    scale: f64,
) -> Result<Floating, Box<dyn Error>> {
    let builder = WindowBuilder::new()
        .with_title("Dot Runtime · Panel")
        .with_inner_size(LogicalSize::new(29.0, 36.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_focused(false)
        .with_visible(false);
    #[cfg(target_os = "macos")]
    let builder = builder.with_focusable(false);
    #[cfg(target_os = "windows")]
    let builder = {
        use tao::platform::windows::WindowBuilderExtWindows;
        builder.with_focusable(false).with_skip_taskbar(true)
    };
    let window = builder.build(target)?;
    #[cfg(target_os = "macos")]
    let hover_proxy = proxy.clone();
    let address = format!("{url}floating");
    let allowed = address.clone();
    let ipc = address.clone();
    let float_id = window.id();
    let webview = WebViewBuilder::new_with_web_context(context)
        .with_url(&address)
        .with_initialization_script(format!(
            "window.drEdgePrefs=['{}','{}'];window.drNativeHover={}",
            prefs.0,
            prefs.1,
            cfg!(target_os = "macos")
        ))
        .with_focused(false)
        .with_accept_first_mouse(true)
        .with_transparent(true)
        .with_ipc_handler(move |r| {
            if r.uri().to_string() != ipc {
                return;
            }
            let event = match r.body().as_str() {
                "ready" => AppEvent::FloatReady(float_id),
                "expand" => AppEvent::Expand,
                "collapse" => AppEvent::Collapse,
                "show-main" => AppEvent::ShowMain,
                "switch-side" => AppEvent::Switch,
                value => match value
                    .strip_prefix("rows:")
                    .and_then(|n| n.split_once(':'))
                    .and_then(|(r, d)| Some((r.parse::<usize>().ok()?, d.parse::<usize>().ok()?)))
                    .filter(|(r, d)| *r <= 129 && *d <= 258)
                {
                    Some((r, d)) => AppEvent::FloatRows(float_id, r, d),
                    None => return,
                },
            };
            let _ = proxy.send_event(event);
        })
        .with_navigation_handler(move |candidate| {
            candidate == allowed || candidate == "about:blank"
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_drag_drop_handler(|_| true)
        .build(&window)?;
    #[cfg(target_os = "macos")]
    let tracking = native_hover::Tracking::new(&window, hover_proxy);
    #[cfg(target_os = "macos")]
    if tracking.is_none() {
        return Err("Native edge tracking unavailable".into());
    }
    Ok(Floating {
        #[cfg(target_os = "macos")]
        _tracking: tracking,
        #[cfg(target_os = "macos")]
        leave_deadline: None,
        webview,
        window,
        expanded: false,
        rows: 0,
        dots: 0,
        left: false,
        area,
        scale,
    })
}
fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let source = match (args.next(), args.next(), args.next()) {
        (None, None, None) => None,
        (Some(flag), Some(path), None)
            if flag == "--status-file" && PathBuf::from(&path).is_absolute() =>
        {
            Some(PathBuf::from(path))
        }
        _ => return Err("Usage: dot-runtime [--status-file ABSOLUTE_PATH]".into()),
    };
    let data = status::app_data_dir()?;
    status::create_private_dir(&data)?;
    let path = match source {
        Some(path) => path,
        None => {
            let path = status::default_status()?;
            status::initialize(&path)?;
            path
        }
    };
    let server = match Server::start(path.clone(), 56428) {
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => Server::start(path, 0)?,
        r => r?,
    };
    let url = server.url();
    let allowed = url.clone();
    let ipc = url.clone();
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let edge_proxy = proxy.clone();
    let main = WindowBuilder::new()
        .with_title("Dot Runtime")
        .with_inner_size(LogicalSize::new(1130.0, 755.0))
        .with_min_inner_size(LogicalSize::new(550.0, 480.0))
        .with_visible(false)
        .build(&event_loop)?;
    let mut context = WebContext::new(Some(data.join("edge-webview")));
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(&url)
        .with_initialization_script_for_main_only(
            include_str!("../../assets/floating-trigger.js"),
            true,
        )
        .with_ipc_handler(move |r| {
            if r.uri().to_string() != ipc {
                return;
            }
            if r.body() == "open-floating" {
                let _ = proxy.send_event(AppEvent::Open);
            } else if let Some(p) = r.body().strip_prefix("prefs:") {
                if let Some((lang, theme)) = p.split_once(':') {
                    if matches!(lang, "zh" | "en") && matches!(theme, "dark" | "light") {
                        let _ = proxy.send_event(AppEvent::Prefs(lang.into(), theme.into()));
                    }
                }
            }
        })
        .with_navigation_handler(move |candidate| {
            candidate == allowed || candidate == "about:blank"
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_drag_drop_handler(|_| true)
        .build(&main)?;
    #[cfg(target_os = "macos")]
    let minimize_target = {
        let target = native_minimize::MinimizeTarget::new(edge_proxy.clone());
        target.bind(&main);
        target
    };
    main.set_visible(true);
    let mut floating: Option<Floating> = None;
    let mut prefs = ("en".to_owned(), "dark".to_owned());
    event_loop.run(move |event, target, flow| {
        let _keep = (&server, &view);
        #[cfg(target_os = "macos")]
        let _keep_minimize_target = &minimize_target;
        *flow = ControlFlow::Wait;
        // Translate a native minimize event only while the actual HWND is
        // still iconic, so a fast taskbar restore cancels a queued minimize.
        #[cfg(target_os = "windows")]
        let event = match event {
            Event::UserEvent(AppEvent::NativeMinimized) if main.is_minimized() => Event::UserEvent(AppEvent::Open),
            other => other,
        };
        match event {
            // Keep the main window and its WebView alive in both modes.
            Event::UserEvent(AppEvent::Open) if floating.is_none() => {
                if let Some(area) = work_area(&main) {
                    let scale = main.current_monitor().map_or(1.0, |m| m.scale_factor());
                    match create(target, &mut context, &url, edge_proxy.clone(), &prefs, area, scale) {
                        Ok(mut f) => {
                            place(&mut f);
                            #[cfg(target_os = "windows")]
                            main.set_minimized(true);
                            #[cfg(not(target_os = "windows"))]
                            main.set_visible(false);
                            #[cfg(target_os = "macos")]
                            native_hover::show_without_focus(&f.window);
                            #[cfg(not(target_os = "macos"))]
                            f.window.set_visible(true);
                            floating = Some(f);
                        }
                        Err(e) => {
                            eprintln!("Edge monitor: {e}");
                            #[cfg(target_os = "windows")]
                            native_windows::show_main(&main);
                        }
                    }
                } else {
                    let _ = view.evaluate_script("document.getElementById('desktop-floating-trigger').textContent='Edge unavailable'");
                    #[cfg(target_os = "windows")]
                    native_windows::show_main(&main);
                }
            }
            Event::UserEvent(AppEvent::Prefs(lang,theme)) => {
                prefs = (lang,theme);
                if let Some(f) = &floating {
                    let _ = f.webview.evaluate_script(&format!("window.drEdgePrefs=['{}','{}'];window.drRefresh?.()",prefs.0,prefs.1));
                }
            }
            Event::UserEvent(AppEvent::FloatRows(id, rows,dots)) => {
                if let Some(f)=floating.as_mut().filter(|f|f.window.id()==id) {
                    if f.rows!=rows||f.dots!=dots {
                        let resized=f.rows.max(1)!=rows.max(1)||f.dots.max(1)!=dots.max(1);
                        f.rows=rows;f.dots=dots;
                        if resized { place(f); }
                    }
                }
            }
            Event::UserEvent(AppEvent::FloatReady(id)) => {
                if let Some(f)=floating.as_mut().filter(|f|f.window.id()==id) {
                    #[cfg(target_os="macos")]
                    if !f.expanded && native_hover::pointer_inside(&f.window) {
                        f.expanded=true; place(f);
                    }
                    #[cfg(target_os="windows")]
                    if !f.expanded && native_windows::pointer_inside(&f.window) {
                        f.expanded=true; place(f);
                    }
                    let _ = f.webview.evaluate_script(&format!("window.drEdgePrefs=['{}','{}'];window.drEdgeState?.({},'{}');window.drRefresh?.()",prefs.0,prefs.1,f.expanded,if f.left {"left"} else {"right"}));
                }
            }
            Event::UserEvent(AppEvent::ShowMain) => show_main(&main, &mut floating),
            #[cfg(target_os = "macos")]
            Event::UserEvent(AppEvent::HoverEntered(id)) => {
                if let Some(f)=floating.as_mut().filter(|f|f.window.id()==id) {
                    f.leave_deadline=None;
                    if !f.expanded { f.expanded=true; place(f); }
                }
            }
            #[cfg(target_os = "macos")]
            Event::UserEvent(AppEvent::HoverLeft(id)) => {
                if let Some(f)=floating.as_mut().filter(|f|f.window.id()==id&&f.expanded) {
                    f.leave_deadline=Some(std::time::Instant::now()+std::time::Duration::from_millis(550));
                }
            }
            Event::UserEvent(AppEvent::Expand) => {
                if let Some(f) = &mut floating {
                    #[cfg(target_os = "macos")]
                    { f.leave_deadline=None; }
                    if !f.expanded { f.expanded = true; place(f); }
                }
            }
            Event::UserEvent(AppEvent::Collapse) => {
                if let Some(f) = &mut floating {
                    // WebView2 may emit a leave while the panel resizes. Only
                    // collapse after its existing 550ms leave delay if pointer
                    // is really outside the live client rectangle.
                    #[cfg(target_os = "windows")]
                    if native_windows::pointer_inside(&f.window) { return; }
                    if f.expanded { f.expanded = false; place(f); }
                }
            }
            Event::UserEvent(AppEvent::Switch) => {
                if let Some(f) = &mut floating { f.left = !f.left; place(f); }
            }
            Event::WindowEvent {window_id,event:WindowEvent::CloseRequested,..} => {
                if window_id == main.id() { *flow = ControlFlow::Exit; }
                else if floating.as_ref().is_some_and(|f| f.window.id() == window_id) {
                    show_main(&main, &mut floating);
                }
            }
            #[cfg(target_os = "windows")]
            Event::WindowEvent {window_id,event:WindowEvent::Resized(_) | WindowEvent::Focused(true),..} if window_id == main.id() => {
                match windows_mode_action(main.is_minimized(), floating.is_some()) {
                    WindowsModeAction::OpenEdge => { let _ = edge_proxy.send_event(AppEvent::NativeMinimized); }
                    WindowsModeAction::RestoreDashboard => show_main(&main, &mut floating),
                    WindowsModeAction::None => {},
                }
            }
            #[cfg(target_os = "macos")]
            Event::WindowEvent {window_id,event:WindowEvent::Resized(_),..} if window_id == main.id() => {
                minimize_target.bind(&main);
            }
            // A deliberate Dock-icon reopen is a safe way back if a display is disconnected.
            #[cfg(target_os = "macos")]
            Event::Reopen { .. } if floating.is_some() => show_main(&main, &mut floating),
            _ => {}
        }
        #[cfg(target_os = "macos")]
        if let Some(f)=&mut floating {
            if let Some(deadline)=f.leave_deadline {
                if std::time::Instant::now()>=deadline {
                    f.leave_deadline=None;
                    if f.expanded && !native_hover::pointer_inside(&f.window) {
                        f.expanded=false; place(f);
                    }
                } else if !matches!(*flow, ControlFlow::Exit) {
                    *flow=ControlFlow::WaitUntil(deadline);
                }
            }
        }
    });
}
fn show_main(main: &Window, floating: &mut Option<Floating>) {
    if let Some(f) = floating.take() {
        f.window.set_visible(false);
        drop(f);
        #[cfg(target_os = "windows")]
        native_windows::show_main(main);
        #[cfg(not(target_os = "windows"))]
        {
            main.set_visible(true);
            main.set_focus();
        }
    }
}
#[cfg(test)]
mod mode_tests {
    use super::*;
    #[test]
    fn windows_mode_actions_follow_native_minimize_and_restore() {
        assert_eq!(windows_mode_action(false, false), WindowsModeAction::None);
        assert_eq!(windows_mode_action(true, false), WindowsModeAction::OpenEdge);
        assert_eq!(windows_mode_action(true, true), WindowsModeAction::None);
        assert_eq!(windows_mode_action(false, true), WindowsModeAction::RestoreDashboard);
    }
    #[test]
    fn edge_anchor_is_stable_during_hover_resize() {
        let a = Area {
            x: 200,
            y: 40,
            w: 2000,
            h: 1400,
        };
        let (w0, h0, x0, y0) = edge_bounds(a, 2.0, false, false, 0, 0);
        let (w1, h1, x1, y1) = edge_bounds(a, 2.0, true, false, 6, 6);
        assert_eq!((w0, h0), (58, 72));
        assert_eq!((w1, h1), (600, 716));
        assert_eq!(x0 + w0 as i32, x1 + w1 as i32);
        assert!(x1 <= x0 && y1 <= y0 && y1 + h1 as i32 >= y0 + h0 as i32);
        assert_eq!(y0 + h0 as i32 / 2, y1 + h1 as i32 / 2);
        assert_eq!(edge_bounds(a, 2.0, false, true, 0, 0).2, a.x);
        assert_eq!(edge_bounds(a, 2.0, true, true, 6, 6).2, a.x);
    }
    #[test]
    fn expanded_height_matches_rows_and_clamps_to_screen() {
        let a = Area {
            x: 100,
            y: 20,
            w: 800,
            h: 720,
        };
        for (n, h) in [
            (0, 178),
            (1, 178),
            (2, 214),
            (3, 250),
            (6, 358),
            (7, 394),
            (129, 720),
        ] {
            let (w, height, x, y) = edge_bounds(a, 1.0, true, false, n, n);
            assert_eq!(height, h);
            let (_, strip_h, _, strip_y) = edge_bounds(a, 1.0, false, false, n, n);
            assert_eq!(strip_h, (24 + 12 * n.clamp(1, 129)).min(720) as u32);
            assert!(strip_y >= 20 && strip_y + strip_h as i32 <= 740);
            assert_eq!(x + w as i32, 900);
            assert!(y >= 20 && y + height as i32 <= 740);
        }
        let tiny = Area {
            x: 0,
            y: 0,
            w: 220,
            h: 180,
        };
        assert_eq!(edge_bounds(tiny, 1.0, true, false, 6, 6), (220, 180, 0, 0));
        let (_, h, _, y) = edge_bounds(a, 1.0, true, false, 0, 40);
        let (_, strip, _, sy) = edge_bounds(a, 1.0, false, false, 0, 40);
        assert!(h >= strip && y <= sy);
    }
}

fn main() {
    if let Err(e) = run() {
        #[cfg(any(not(target_os = "windows"), debug_assertions))]
        eprintln!("Dot Runtime could not start: {e}");
        #[cfg(target_os = "windows")]
        {
            // In release builds the error is intentionally not surfaced verbatim.
            let _ = &e;
            native_windows::show_startup_error();
        }
        std::process::exit(1)
    }
}
