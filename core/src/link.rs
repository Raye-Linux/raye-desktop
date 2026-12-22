//! The link to KWin: its windows and virtual desktops, over a Wayland
//! connection of our own on a thread that sleeps until KWin says something.
//! KWin only lets programs in whose desktop entry asks for these interfaces
//! (X-KDE-Wayland-Interfaces).

use crate::model::Desk;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_plasma::plasma_virtual_desktop::client::{
    org_kde_plasma_virtual_desktop::{self as desktop, OrgKdePlasmaVirtualDesktop as Desktop},
    org_kde_plasma_virtual_desktop_management::{self as desktops, OrgKdePlasmaVirtualDesktopManagement as Desktops},
};
use wayland_protocols_plasma::plasma_window_management::client::{
    org_kde_plasma_window::{self as window, OrgKdePlasmaWindow as PlasmaWindow},
    org_kde_plasma_window_management::{self as windows, OrgKdePlasmaWindowManagement as Windows},
};

// org_kde_plasma_window_management.state
const ACTIVE: u32 = 0x1;
const MINIMIZED: u32 = 0x2;
const ATTENTION: u32 = 0x80;
const SKIP_TASKBAR: u32 = 0x1000;

/// The oldest protocol with window uuids, and the newest this is written for.
const WINDOWS_VERSION: std::ops::RangeInclusive<u32> = 13..=16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Activate,
    Minimize,
    Close,
}

#[derive(Default)]
struct Shared {
    desk: Desk,
    handles: HashMap<String, PlasmaWindow>,
    manager: Option<Windows>,
}

pub struct Link {
    connection: Connection,
    shared: Arc<Mutex<Shared>>,
    ended: Arc<AtomicBool>,
}

struct State {
    shared: Arc<Mutex<Shared>>,
    changed: bool,
}

// A panic elsewhere must not take the taskbar with it: the data is plain.
fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl Link {
    /// Connects and starts the thread. `changed` runs on that thread after a
    /// batch of events that moved something the taskbar shows.
    pub fn open(changed: impl Fn() + Send + 'static) -> Result<Link, String> {
        let connection = Connection::connect_to_env().map_err(|e| format!("no Wayland session: {e}"))?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection).map_err(|e| e.to_string())?;
        let handle = queue.handle();
        let manager: Windows = globals
            .bind(&handle, WINDOWS_VERSION, ())
            .map_err(|e| format!("KWin does not share its windows with this program: {e}"))?;
        // without it every window counts as being on the desktop in use
        let desktops: Option<Desktops> = globals.bind(&handle, 1..=2, ()).ok();
        if desktops.is_none() {
            eprintln!("raye-desktop: no virtual desktops from KWin");
        }
        let shared = Arc::new(Mutex::new(Shared { manager: Some(manager), ..Shared::default() }));
        let mut state = State { shared: shared.clone(), changed: false };
        let ended = Arc::new(AtomicBool::new(false));
        let over = ended.clone();
        std::thread::Builder::new()
            .name("kwin-link".into())
            .stack_size(256 * 1024)
            .spawn(move || loop {
                if let Err(e) = queue.blocking_dispatch(&mut state) {
                    eprintln!("raye-desktop: the link to KWin ended: {e}");
                    over.store(true, Ordering::Release);
                    changed();
                    break;
                }
                if std::mem::take(&mut state.changed) {
                    changed();
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Link { connection, shared, ended })
    }

    /// KWin is gone: nothing here will change any more.
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    pub fn with_desk<T>(&self, f: impl FnOnce(&mut Desk) -> T) -> T {
        f(&mut lock(&self.shared).desk)
    }

    pub fn act(&self, id: &str, action: Action) {
        if let Some(w) = lock(&self.shared).handles.get(id) {
            match action {
                Action::Activate => w.set_state(ACTIVE | MINIMIZED, ACTIVE),
                Action::Minimize => w.set_state(MINIMIZED, MINIMIZED),
                Action::Close => w.close(),
            }
        }
        self.flush();
    }

    pub fn show_desktop(&self, on: bool) {
        if let Some(m) = &lock(&self.shared).manager {
            m.show_desktop(u32::from(on));
        }
        self.flush();
    }

    fn flush(&self) {
        if let Err(e) = self.connection.flush() {
            eprintln!("raye-desktop: KWin did not get the request: {e}");
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<Windows, ()> for State {
    fn event(state: &mut Self, manager: &Windows, event: windows::Event, _: &(), _: &Connection, handle: &QueueHandle<Self>) {
        match event {
            windows::Event::WindowWithUuid { uuid, .. } => {
                let window = manager.get_window_by_uuid(uuid.clone(), handle, uuid.clone());
                lock(&state.shared).handles.insert(uuid, window);
            }
            windows::Event::ShowDesktopChanged { state: on } => {
                lock(&state.shared).desk.showing_desktop = on != 0;
                state.changed = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<PlasmaWindow, String> for State {
    fn event(state: &mut Self, proxy: &PlasmaWindow, event: window::Event, id: &String, _: &Connection, _: &QueueHandle<Self>) {
        let mut shared = lock(&state.shared);
        if let window::Event::Unmapped = event {
            shared.desk.remove(id);
            shared.handles.remove(id);
            proxy.destroy();
            state.changed = true;
            return;
        }
        // while a window is dragged this comes at every frame
        if let window::Event::Geometry { x, y, width, height } = event {
            let centre = (x + (width / 2) as i32, y + (height / 2) as i32);
            let moved = shared.desk.place(id, centre);
            state.changed |= moved && shared.desk.window(id).is_some_and(|w| w.ready);
            return;
        }
        let w = shared.desk.window_mut(id);
        let before = w.clone();
        match event {
            window::Event::TitleChanged { title } => w.title = title,
            window::Event::AppIdChanged { app_id } => w.app_id = app_id,
            window::Event::ResourceNameChanged { resource_name } => w.resource_name = resource_name,
            window::Event::ThemedIconNameChanged { name } => w.icon = name,
            window::Event::PidChanged { pid } => w.pid = pid,
            window::Event::StateChanged { flags } => {
                w.active = flags & ACTIVE != 0;
                w.minimized = flags & MINIMIZED != 0;
                w.attention = flags & ATTENTION != 0;
                w.skip_taskbar = flags & SKIP_TASKBAR != 0;
            }
            window::Event::ParentWindow { parent } => w.parent = parent.and_then(|p| p.data::<String>().cloned()),
            window::Event::VirtualDesktopEntered { id } => {
                if !w.desktops.contains(&id) {
                    w.desktops.push(id);
                }
            }
            window::Event::VirtualDesktopLeft { is } => w.desktops.retain(|d| *d != is),
            window::Event::InitialState => w.ready = true,
            _ => {}
        }
        state.changed |= w.ready && *w != before;
    }
}

impl Dispatch<Desktops, ()> for State {
    fn event(state: &mut Self, manager: &Desktops, event: desktops::Event, _: &(), _: &Connection, handle: &QueueHandle<Self>) {
        match event {
            desktops::Event::DesktopCreated { desktop_id, .. } => {
                manager.get_virtual_desktop(desktop_id.clone(), handle, desktop_id);
            }
            desktops::Event::DesktopRemoved { .. } => state.changed = true,
            _ => {}
        }
    }
}

impl Dispatch<Desktop, String> for State {
    fn event(state: &mut Self, _: &Desktop, event: desktop::Event, id: &String, _: &Connection, _: &QueueHandle<Self>) {
        if let desktop::Event::Activated = event {
            lock(&state.shared).desk.current_desktop.clone_from(id);
            state.changed = true;
        }
    }
}
