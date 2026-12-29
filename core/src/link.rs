//! The link to labwc (wlroots): its windows and outputs over
//! zwlr_foreign_toplevel_management_v1, on a dedicated thread that sleeps
//! until the compositor says something.

use crate::model::Desk;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use wayland_client::backend::ObjectId;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_output::{self, WlOutput},
    wl_registry,
    wl_seat::{self, WlSeat},
};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as toplevel, State as WlrState, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self as manager, ZwlrForeignToplevelManagerV1},
};

/// Minimum and maximum zwlr_foreign_toplevel_manager_v1 versions supported.
const MANAGER_VERSION: std::ops::RangeInclusive<u32> = 1..=3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Activate,
    Minimize,
    Close,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OutputGeom {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl OutputGeom {
    fn centre(self) -> Option<(i32, i32)> {
        if self.width > 0 && self.height > 0 {
            Some((self.x + self.width / 2, self.y + self.height / 2))
        } else {
            None
        }
    }
}

/// Decoded flags from zwlr_foreign_toplevel_handle_v1::Event::State.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DecodedState {
    active: bool,
    minimized: bool,
    maximized: bool,
    fullscreen: bool,
}

fn decode_wlr_states(bytes: &[u8]) -> DecodedState {
    let mut out = DecodedState::default();
    for chunk in bytes.as_chunks::<4>().0 {
        let code = u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if code == WlrState::Maximized as u32 {
            out.maximized = true;
        } else if code == WlrState::Minimized as u32 {
            out.minimized = true;
        } else if code == WlrState::Activated as u32 {
            out.active = true;
        } else if code == WlrState::Fullscreen as u32 {
            out.fullscreen = true;
        }
    }
    out
}

/// Tracks which windows were minimized by `show_desktop(true)` so they can be
/// restored cleanly on `show_desktop(false)`.
#[derive(Default)]
struct ShowDesktopTracker {
    saved: Vec<String>,
}

impl ShowDesktopTracker {
    /// Returns window IDs to minimize now when entering show-desktop mode.
    fn enter(&mut self, desk: &mut Desk) -> Vec<String> {
        let to_minimize: Vec<String> = desk
            .shown()
            .into_iter()
            .filter(|w| !w.minimized)
            .map(|w| w.id)
            .collect();
        self.saved = to_minimize.clone();
        desk.showing_desktop = !self.saved.is_empty();
        to_minimize
    }

    /// Returns window IDs to restore when leaving show-desktop mode.
    fn leave(&mut self, desk: &mut Desk) -> Vec<String> {
        desk.showing_desktop = false;
        let ids = std::mem::take(&mut self.saved);
        ids.into_iter().filter(|id| desk.window(id).is_some()).collect()
    }

    fn remove(&mut self, id: &str, desk: &mut Desk) {
        self.saved.retain(|s| s != id);
        if self.saved.is_empty() {
            desk.showing_desktop = false;
        }
    }

    fn clear(&mut self, desk: &mut Desk) {
        self.saved.clear();
        desk.showing_desktop = false;
    }
}

#[derive(Default)]
struct Shared {
    desk: Desk,
    handles: HashMap<String, ZwlrForeignToplevelHandleV1>,
    /// Output ObjectId -> latest known logical geometry.
    outputs: HashMap<ObjectId, OutputGeom>,
    /// Window ID -> ordered outputs the window currently occupies.
    window_outputs: HashMap<String, Vec<ObjectId>>,
    seat: Option<WlSeat>,
    show_desktop: ShowDesktopTracker,
}

impl Shared {
    fn update_window_output(&mut self, id: &str) -> bool {
        let centre = self
            .window_outputs
            .get(id)
            .and_then(|list| list.first())
            .and_then(|oid| self.outputs.get(oid))
            .and_then(|g| g.centre());
        if let Some(c) = centre {
            self.desk.place(id, c)
        } else {
            false
        }
    }
}

pub struct Link {
    connection: Connection,
    shared: Arc<Mutex<Shared>>,
    ended: Arc<AtomicBool>,
}

struct State {
    shared: Arc<Mutex<Shared>>,
    changed: bool,
    /// Keeps the manager proxy alive for the lifetime of the thread.
    _manager: Option<ZwlrForeignToplevelManagerV1>,
    /// Keeps bound wl_output proxies alive.
    _outputs: Vec<WlOutput>,
}

// A panic elsewhere must not take the taskbar with it: the data is plain.
fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

fn next_window_id() -> String {
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    format!("wlr-{}", NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

impl Link {
    /// Connects to the Wayland compositor (labwc) and starts the event thread.
    /// `changed` runs on that thread after a batch of events that moved
    /// something the taskbar shows.
    pub fn open(changed: impl Fn() + Send + 'static) -> Result<Link, String> {
        let connection = Connection::connect_to_env().map_err(|e| format!("no Wayland session: {e}"))?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection).map_err(|e| e.to_string())?;
        let handle = queue.handle();

        let manager: ZwlrForeignToplevelManagerV1 = globals
            .bind(&handle, MANAGER_VERSION, ())
            .map_err(|e| format!("compositor does not expose zwlr_foreign_toplevel_manager_v1: {e}"))?;
        let seat: Option<WlSeat> = globals.bind(&handle, 1..=9, ()).ok();
        if seat.is_none() {
            eprintln!("raye-desktop: no wl_seat from compositor; window activation will be unavailable");
        }

        let mut bound_outputs = Vec::new();
        for global in globals.contents().clone_list() {
            if global.interface == WlOutput::interface().name {
                let version = global.version.min(4);
                let output: WlOutput = globals.registry().bind(global.name, version, &handle, ());
                bound_outputs.push(output);
            }
        }

        let shared = Arc::new(Mutex::new(Shared {
            seat,
            ..Shared::default()
        }));
        let mut state = State {
            shared: shared.clone(),
            changed: false,
            _manager: Some(manager),
            _outputs: bound_outputs,
        };
        let ended = Arc::new(AtomicBool::new(false));
        let over = ended.clone();

        std::thread::Builder::new()
            .name("labwc-link".into())
            .stack_size(256 * 1024)
            .spawn(move || loop {
                if let Err(e) = queue.blocking_dispatch(&mut state) {
                    eprintln!("raye-desktop: the link to labwc ended: {e}");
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

    /// The compositor connection is gone: nothing here will change any more.
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    pub fn with_desk<T>(&self, f: impl FnOnce(&mut Desk) -> T) -> T {
        f(&mut lock(&self.shared).desk)
    }

    pub fn act(&self, id: &str, action: Action) {
        let mut shared = lock(&self.shared);
        if let Some(handle) = shared.handles.get(id).cloned() {
            match action {
                Action::Activate => {
                    let minimized = shared.desk.window(id).is_some_and(|w| w.minimized);
                    if minimized {
                        handle.unset_minimized();
                    }
                    if let Some(seat) = &shared.seat {
                        handle.activate(seat);
                    }
                    let Shared { desk, show_desktop, .. } = &mut *shared;
                    show_desktop.clear(desk);
                }
                Action::Minimize => handle.set_minimized(),
                Action::Close => handle.close(),
            }
        }
        drop(shared);
        self.flush();
    }

    pub fn show_desktop(&self, on: bool) {
        let mut shared = lock(&self.shared);
        if on {
            let ids = {
                let Shared { desk, show_desktop, .. } = &mut *shared;
                show_desktop.enter(desk)
            };
            for id in ids {
                if let Some(h) = shared.handles.get(&id) {
                    h.set_minimized();
                }
            }
        } else {
            let ids = {
                let Shared { desk, show_desktop, .. } = &mut *shared;
                show_desktop.leave(desk)
            };
            for id in ids {
                if let Some(h) = shared.handles.get(&id) {
                    h.unset_minimized();
                }
            }
        }
        drop(shared);
        self.flush();
    }

    fn flush(&self) {
        if let Err(e) = self.connection.flush() {
            eprintln!("raye-desktop: labwc did not get the request: {e}");
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            if interface == WlOutput::interface().name {
                let output: WlOutput = registry.bind(name, version.min(4), handle, ());
                state._outputs.push(output);
            }
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(_: &mut Self, _: &WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlOutput, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let mut shared = lock(&state.shared);
        let oid = proxy.id();
        match event {
            wl_output::Event::Geometry { x, y, .. } => {
                let g = shared.outputs.entry(oid).or_default();
                g.x = x;
                g.y = y;
            }
            wl_output::Event::Mode { flags: WEnum::Value(mode_flags), width, height, .. }
                if mode_flags.contains(wl_output::Mode::Current) =>
            {
                let g = shared.outputs.entry(oid).or_default();
                g.width = width;
                g.height = height;
            }
            wl_output::Event::Done => {
                let affected: Vec<String> = shared
                    .window_outputs
                    .iter()
                    .filter(|(_, oids)| oids.contains(&oid))
                    .map(|(wid, _)| wid.clone())
                    .collect();
                for wid in affected {
                    state.changed |= shared.update_window_output(&wid);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        manager::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, next_window_id()),
    ]);

    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let manager::Event::Toplevel { toplevel } = event {
            if let Some(id) = toplevel.data::<String>().cloned() {
                lock(&state.shared).handles.insert(id, toplevel);
            }
        }
    }
}

impl Dispatch<ZwlrForeignToplevelHandleV1, String> for State {
    fn event(
        state: &mut Self,
        proxy: &ZwlrForeignToplevelHandleV1,
        event: toplevel::Event,
        id: &String,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let mut shared = lock(&state.shared);
        if let toplevel::Event::Closed = event {
            shared.desk.remove(id);
            shared.handles.remove(id);
            shared.window_outputs.remove(id);
            let Shared { desk, show_desktop, .. } = &mut *shared;
            show_desktop.remove(id, desk);
            proxy.destroy();
            state.changed = true;
            return;
        }

        match event {
            toplevel::Event::Title { title } => {
                let w = shared.desk.window_mut(id);
                if w.title != title {
                    w.title = title;
                    state.changed |= w.ready;
                }
            }
            toplevel::Event::AppId { app_id } => {
                let w = shared.desk.window_mut(id);
                if w.app_id != app_id {
                    w.app_id = app_id;
                    state.changed |= w.ready;
                }
            }
            toplevel::Event::OutputEnter { output } => {
                let oid = output.id();
                let list = shared.window_outputs.entry(id.clone()).or_default();
                if !list.contains(&oid) {
                    list.push(oid);
                }
                if shared.update_window_output(id) {
                    let ready = shared.desk.window(id).is_some_and(|w| w.ready);
                    state.changed |= ready;
                }
            }
            toplevel::Event::OutputLeave { output } => {
                let oid = output.id();
                if let Some(list) = shared.window_outputs.get_mut(id) {
                    list.retain(|o| *o != oid);
                }
                if shared.update_window_output(id) {
                    let ready = shared.desk.window(id).is_some_and(|w| w.ready);
                    state.changed |= ready;
                }
            }
            toplevel::Event::State { state: raw } => {
                let decoded = decode_wlr_states(&raw);
                let w = shared.desk.window_mut(id);
                let changed = w.active != decoded.active || w.minimized != decoded.minimized;
                w.active = decoded.active;
                w.minimized = decoded.minimized;
                let ready = w.ready;
                if decoded.active && !decoded.minimized && shared.desk.showing_desktop {
                    let Shared { desk, show_desktop, .. } = &mut *shared;
                    show_desktop.clear(desk);
                    state.changed = true;
                }
                state.changed |= ready && changed;
            }
            toplevel::Event::Parent { parent } => {
                let parent_id = parent.and_then(|p| p.data::<String>().cloned());
                let w = shared.desk.window_mut(id);
                if w.parent != parent_id {
                    w.parent = parent_id;
                    state.changed |= w.ready;
                }
            }
            toplevel::Event::Done => {
                let w = shared.desk.window_mut(id);
                if !w.ready {
                    w.ready = true;
                    state.changed = true;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_states(states: &[WlrState]) -> Vec<u8> {
        states.iter().flat_map(|s| (*s as u32).to_ne_bytes()).collect()
    }

    #[test]
    fn decodes_wlr_toplevel_state_bytes() {
        let bytes = encode_states(&[WlrState::Activated, WlrState::Maximized]);
        let decoded = decode_wlr_states(&bytes);
        assert!(decoded.active);
        assert!(decoded.maximized);
        assert!(!decoded.minimized);
        assert!(!decoded.fullscreen);

        let min_bytes = encode_states(&[WlrState::Minimized, WlrState::Fullscreen]);
        let decoded_min = decode_wlr_states(&min_bytes);
        assert!(!decoded_min.active);
        assert!(decoded_min.minimized);
        assert!(decoded_min.fullscreen);
    }

    #[test]
    fn ignores_trailing_truncated_state_bytes() {
        let mut bytes = encode_states(&[WlrState::Activated]);
        bytes.extend_from_slice(&[0x01, 0x02]);
        let decoded = decode_wlr_states(&bytes);
        assert!(decoded.active);
        assert!(!decoded.minimized);
    }

    #[test]
    fn output_geom_computes_centre_only_when_sized() {
        assert_eq!(OutputGeom { x: 0, y: 0, width: 0, height: 0 }.centre(), None);
        assert_eq!(OutputGeom { x: 1920, y: 0, width: 1920, height: 1080 }.centre(), Some((2880, 540)));
    }

    #[test]
    fn show_desktop_minimizes_only_open_windows_and_restores_surviving_ones() {
        let mut desk = Desk::default();
        for (id, minimized) in [("wlr-1", false), ("wlr-2", true), ("wlr-3", false)] {
            let w = desk.window_mut(id);
            w.app_id = format!("app-{id}");
            w.minimized = minimized;
            w.ready = true;
        }

        let mut tracker = ShowDesktopTracker::default();
        let to_min = tracker.enter(&mut desk);
        assert_eq!(to_min, vec!["wlr-1", "wlr-3"]);
        assert!(desk.showing_desktop);

        // Simulate wlr-3 closing while showing desktop
        desk.remove("wlr-3");
        tracker.remove("wlr-3", &mut desk);
        assert!(desk.showing_desktop);

        let to_restore = tracker.leave(&mut desk);
        assert_eq!(to_restore, vec!["wlr-1"]);
        assert!(!desk.showing_desktop);
    }
}
