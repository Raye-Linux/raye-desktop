// The volume, brightness and microphone displays of the session: the same
// pill as on Plasma (OsdItem.qml), against the taskbar of the screen with
// the focus, centred along it, the pill 24 px from the bar (from the
// bottom of the screen when the bar hides). The media key and power services
// ask for it (ShellBus).
import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell
import org.raye.desktop
import org.raye.shell

import "shelllogic.js" as Logic

Window {
    id: popup

    // the session's state (quick settings' Backend.qml)
    property var system: null
    // what the last key was about: volume, microphone, or told: what came
    // with the call (the brightness, a switch)
    property string what: ""
    property var told: null
    readonly property int gap: 24
    // 100 % for the sound server (PA_VOLUME_NORM)
    readonly property int fullVolume: 65536

    readonly property Item osd: loader.item
    readonly property var place: Logic.osdLayer(ShellTokens.barEdge, gap, osd ? osd.shadowRoom : 0)
    readonly property var shown: what === "told" ? told : Logic.osdFor(what, system ? {
        volume: system.volume,
        muted: system.muted,
        micVolume: system.source ? Math.round(system.source.volume / popup.fullVolume * 100) : 0,
        micMuted: system.micMuted
    } : {})

    // the pill's clear room makes the gap; any more is room on the bar's side
    width: Math.max(1, (osd ? osd.width : 1) + (place.edge === "left" || place.edge === "right" ? place.margin : 0))
    height: Math.max(1, (osd ? osd.height : 1) + (place.edge === "top" || place.edge === "bottom" ? place.margin : 0))
    color: "transparent"
    // clicks go through, except on the media card's buttons
    flags: Qt.FramelessWindowHint | Qt.WindowDoesNotAcceptFocus
           | (osd && osd.interactive ? 0 : Qt.WindowTransparentForInput)
    visible: false
    // declared inside the shell's Item: without this Qt waits for that
    // item's window, which never shows, before showing this one
    transientParent: null

    LayerShell.Window.scope: "on-screen-display"
    // above everything, fullscreen games included
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    // one edge only: the compositor centres it along the bar, and with no
    // zone of its own it keeps it off the bar's
    LayerShell.Window.anchors: place.edge === "top" ? LayerShell.Window.AnchorTop
                             : place.edge === "left" ? LayerShell.Window.AnchorLeft
                             : place.edge === "right" ? LayerShell.Window.AnchorRight
                             : LayerShell.Window.AnchorBottom
    LayerShell.Window.exclusionZone: 0
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone

    Loader {
        id: loader
        source: Views.osd("OsdItem.qml")
        // the room, if any, on the bar's side
        x: popup.place.edge === "left" ? popup.width - width : 0
        y: popup.place.edge === "top" ? popup.height - height : 0
        onLoaded: item.shownWindow = Qt.binding(() => popup.visible)
    }

    Timer {
        id: hideTimer
        onTriggered: {
            popup.visible = false
            if (popup.osd)
                popup.osd.hidden()
        }
    }

    function apply() {
        const s = shown
        if (!osd || !s)
            return
        osd.osdMaxValue = 100
        osd.showingProgress = s.progress
        osd.osdValue = s.progress ? s.value
                     : what === "told" ? s.text
                     : s.text === "micMuted" ? i18ndc("plasmashell", "OSD informing that the microphone is muted, keep short", "Microphone Muted")
                     : i18ndc("plasmashell", "OSD informing that the system is muted, keep short", "Audio Muted")
        osd.osdAdditionalText = ""
        osd.icon = s.icon
    }

    // a level that changes while it shows (the sound server answers after
    // the key) is shown, and keeps it up
    onShownChanged: {
        if (visible) {
            apply()
            hideTimer.restart()
        }
    }

    // `value`: a percentage or a text
    function tell(icon, value, screen) {
        const progress = typeof value === "number"
        told = { icon: icon, progress: progress, value: progress ? value : 0, text: progress ? "" : value }
        show("told", screen)
    }

    // `screen`: the screen of the taskbar with the focus
    function show(kind, screen) {
        if (!osd || !(kind === "told" ? told : Logic.osdFor(kind, {})))
            return
        if (visible && screen && popup.screen !== screen) {
            visible = false
            osd.hidden()
        }
        if (screen) {
            popup.screen = screen
            // layer-shell-qt puts the surface on the screen under this point
            popup.x = screen.virtualX
            popup.y = screen.virtualY
        }
        what = kind
        apply()
        visible = true
        osd.show()
        hideTimer.interval = osd.timeout
        hideTimer.restart()
    }
}
