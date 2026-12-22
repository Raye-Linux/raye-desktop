// What the shell's windows decide, kept apart from them so tests can run it.
.pragma library

// how much of a hidden taskbar still gets the pointer
var HIDDEN_STRIP = 2

// One taskbar and one wallpaper per output: Qt can list the same output
// twice for a moment while Hyprland sets the screens up, and a panel made
// for each entry gave two taskbars stacked on one screen.
function uniqueScreens(screens) {
    const out = []
    const seen = {}
    for (let i = 0; i < (screens ? screens.length : 0); ++i) {
        const s = screens[i]
        const key = s && s.name ? s.name : "#" + i
        if (seen[key])
            continue
        seen[key] = true
        out.push(s)
    }
    return out
}

// 24 hours or 12: "auto" follows the language's own clock (localeFormat,
// the locale's short time format: "h:mm AP" or "HH:mm"), "true"/"false"
// force it. The clock applet's rule (clocklogic.js use24h), kept the same
// by tst_hyprlogic.qml.
function use24h(setting, localeFormat) {
    if (setting === "true" || setting === true)
        return true
    if (setting === "false" || setting === false)
        return false
    return !/a/i.test(String(localeFormat || "").replace(/'[^']*'/g, ""))
}

// Do not disturb is on: until a time still ahead, or an app asked for it.
// The clock applet's rule, for the centre on Hyprland.
function dndActive(inhibitedUntil, now, byApplication) {
    if (byApplication)
        return true
    return inhibitedUntil instanceof Date && !isNaN(inhibitedUntil.getTime()) && inhibitedUntil > now
}

// Seconds left of a focus session, 0 when over or off.
function focusRemaining(until, now) {
    if (!(until instanceof Date) || isNaN(until.getTime()))
        return 0
    return Math.max(0, Math.ceil((until.getTime() - now.getTime()) / 1000))
}

// Whether the bar is out of sight: only with the setting on, and never
// while the pointer is on it or a Start / quick settings / centre flyout is open.
function barHidden(autoHide, hovered, popupOpen) {
    return !!autoHide && !hovered && !popupOpen
}

// The surface's height: the whole bar, or the strip while it is hidden.
function surfaceHeight(barHeight, hidden) {
    return hidden ? HIDDEN_STRIP : barHeight
}

// What the bar keeps free of windows: nothing while it hides itself.
function exclusiveZone(barHeight, autoHide) {
    return autoHide ? 0 : barHeight
}

// plasmashell's icons for a level (shell/osd.cpp), so both desktops agree
function volumeIcon(percent) {
    if (percent <= 25) return "audio-volume-low"
    if (percent <= 75) return "audio-volume-medium"
    if (percent <= 100) return "audio-volume-high"
    if (percent <= 125) return "audio-volume-high-warning"
    return "audio-volume-high-danger"
}

function microphoneIcon(percent) {
    if (percent <= 25) return "microphone-sensitivity-low"
    if (percent <= 75) return "microphone-sensitivity-medium"
    return "microphone-sensitivity-high"
}

// What OsdItem shows for a key ("volume", "microphone", "brightness"),
// from the session's state { volume, muted, micVolume, micMuted,
// brightness }: a level, or words when muted ("muted" and "micMuted",
// which the QML translates). null for anything else.
function osdFor(what, state) {
    const s = state || {}
    switch (what) {
    case "volume":
        if (s.muted || !(s.volume > 0))
            return { icon: "audio-volume-muted", progress: false, value: 0, text: "muted" }
        return { icon: volumeIcon(s.volume), progress: true, value: s.volume, text: "" }
    case "microphone":
        if (s.micMuted || !(s.micVolume > 0))
            return { icon: "microphone-sensitivity-muted", progress: false, value: 0, text: "micMuted" }
        return { icon: microphoneIcon(s.micVolume), progress: true, value: s.micVolume, text: "" }
    case "brightness":
        return { icon: "video-display-brightness", progress: true, value: s.brightness || 0, text: "" }
    }
    return null
}

// Where the display goes as a layer: anchored to the bar's edge only, so
// the compositor centres it along the bar, off the bar's own zone, and
// `gap` from it counted from what it draws (`inset`: its clear room)
function osdLayer(edge, gap, inset) {
    const e = ["top", "left", "right"].indexOf(edge) >= 0 ? edge : "bottom"
    return { edge: e, margin: Math.max(0, (gap || 0) - Math.max(0, inset || 0)) }
}

// The tray icons that show on the taskbar itself: those that ask for
// attention. The others wait behind the arrow, as Raye sets Plasma's tray.
function trayOnBar(items) {
    return items.filter(i => i.attention)
}
function trayInFlyout(items) {
    return items.filter(i => !i.attention)
}
