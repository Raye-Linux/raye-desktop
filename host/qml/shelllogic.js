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

// What is left of it, 1 to 0, or -1 when there is none.
function focusFraction(remaining, minutes) {
    return remaining > 0 && minutes > 0 ? Math.min(1, remaining / (minutes * 60)) : -1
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

// --- the desktop's icons ---------------------------------------------------

// the sizes the desktop's menu names, and every step of Ctrl and the wheel
var ICON_SIZES = { small: 32, medium: 48, large: 96 }
var ICON_STEPS = [22, 32, 48, 64, 96, 128, 256]

// the menu's three sizes; Ctrl and the wheel give others in between
function iconSizeName(size) {
    return size <= ICON_SIZES.small ? "small" : size >= ICON_SIZES.large ? "large" : "medium"
}

function nextIconSize(size, delta) {
    if (delta > 0)
        return ICON_STEPS.find(s => s > size) || size
    return ICON_STEPS.slice().reverse().find(s => s < size) || size
}

// room for the picture and two lines of name
function iconCell(iconSize) {
    return Qt.size(Math.max(84, iconSize + 32), iconSize + 52)
}

function cellAt(x, y, cell, columns, rows) {
    return Qt.point(Math.max(0, Math.min(columns - 1, Math.floor(x / cell.width))),
                    Math.max(0, Math.min(rows - 1, Math.floor(y / cell.height))))
}

// the icon under a point, -1 for none
function iconAt(cells, x, y, cell) {
    const column = Math.floor(x / cell.width), row = Math.floor(y / cell.height)
    return cells.findIndex(c => c && c.x === column && c.y === row)
}

// the icons a rectangle touches, their margin aside
function iconsIn(cells, rect, cell) {
    const edge = 8, out = []
    cells.forEach((c, i) => {
        if (!c)
            return
        const x = c.x * cell.width, y = c.y * cell.height
        if (rect.x < x + cell.width - edge && rect.x + rect.width > x + edge
                && rect.y < y + cell.height - edge && rect.y + rect.height > y + edge)
            out.push(i)
    })
    return out
}

// how much of a file's name comes before its extension
function stemLength(name) {
    const dot = name.lastIndexOf(".")
    return dot > 0 ? dot : name.length
}

// the part of a screen the taskbar leaves free
function freeArea(width, height, edge, thickness) {
    return Qt.rect(edge === "left" ? thickness : 0, edge === "top" ? thickness : 0,
                   width - (edge === "left" || edge === "right" ? thickness : 0),
                   height - (edge === "top" || edge === "bottom" ? thickness : 0))
}

// The part of a popup's space its window covers: the box, with room for its
// shadow, and up to the bar, where the box slides from.
function flyoutCrop(box, width, height, edge) {
    const room = 24
    const left = edge === "left" ? 0 : Math.max(0, Math.floor(box.x) - room)
    const top = edge === "top" ? 0 : Math.max(0, Math.floor(box.y) - room)
    const right = edge === "right" ? width : Math.min(width, Math.ceil(box.x + box.width) + room)
    const bottom = edge === "bottom" ? height : Math.min(height, Math.ceil(box.y + box.height) + room)
    return Qt.rect(left, top, Math.max(1, right - left), Math.max(1, bottom - top))
}

// Where a row this wide starts in the middle of the bar: moved to the left
// when its end would run into the clock's part, never past the margin.
function centredStart(barWidth, rowWidth, endWidth, margin) {
    return Math.max(margin, Math.round(Math.min((barWidth - rowWidth) / 2, barWidth - endWidth - margin - rowWidth)))
}

// The events as raye-calendar-tool prints them; its times have no zone and
// are local. One that cannot be read is left out.
function parseAgenda(text) {
    let list
    try {
        list = JSON.parse(text)
    } catch (e) {
        return []
    }
    return (Array.isArray(list) ? list : []).map(e => ({
        title: String(e.title || ""), start: new Date(e.start), end: new Date(e.end), allDay: !!e.allDay,
        color: String(e.color || ""), holiday: !!e.holiday
    })).filter(e => !isNaN(e.start.getTime()) && !isNaN(e.end.getTime()))
}

// A notification goes next to the open quick settings, not over them; when
// there is no room it stays in its corner.
function toastLift(taken, height, space) {
    return taken > 0 && taken + height <= space ? taken : 0
}
