// Start and Search: the Raye Start applet's own frame and backend, in a
// flyout above the taskbar. The backend is made a while after login and
// kept, so Start opens with everything on it.
import QtQuick
import org.raye.desktop
import org.raye.shell

Flyout {
    id: popup

    layerName: "raye-start"
    alwaysReady: true
    title: i18nd("raye_shell_start", "Start")
    content: frame.item
    box: Qt.rect(frame.x, frame.y, frame.width, frame.height)
    readonly property bool open: visible && !!frame.item && (frame.item.shown || frame.item.presenting)
    readonly property string mode: frame.item ? frame.item.mode : "start"
    // where the Start button was when Start was opened: { x, y, width, height }
    // on the desktop. Nothing says that it moved with its bar.
    property var button: null
    // what this PC can do: sleep, restart... and doing it; made when asked
    function sessions() {
        backend.asynchronous = false
        backend.active = true
        return backend.item ? backend.item.sessions : null
    }
    function power(action) {
        if (sessions())
            backend.item.power(action)
    }

    onOutsideClicked: close()

    Loader {
        id: backend
        active: false
        asynchronous: true
        source: Views.url("org.raye.start", "Backend.qml")
        onLoaded: {
            item.applet = null
            item.done.connect(popup.close)
            item.appsWanted = true
            item.categoriesWanted = true
        }
    }
    Timer {
        interval: 10000
        running: true
        onTriggered: {
            backend.active = true
            if (frame.item)
                frame.item.prepare()
        }
    }

    Loader {
        id: frame
        focus: true
        source: Views.url("org.raye.start", "StartFrame.qml")
        onLoaded: {
            item.backend = Qt.binding(() => backend.item)
            item.requestClose.connect(popup.close)
            item.closed.connect(() => popup.visible = false)
        }
        // on the top or a side: next to the Start button, off the bar
        readonly property var edgePlace: {
            const edge = ShellTokens.barEdge
            if (edge === "bottom" || !frame.item)
                return null
            const b = popup.button || Qt.rect(0, 0, 0, 0)
            const t = ShellTokens.taskbarHeight
            // the space starts where the bar ends
            const ox = (popup.screen ? popup.screen.virtualX : 0) + (edge === "left" ? t : 0)
            const oy = (popup.screen ? popup.screen.virtualY : 0) + (edge === "top" ? t : 0)
            const button = { x: b.x - ox, y: b.y - oy, width: b.width, height: b.height }
            const centred = edge === "top" && !ShellSettings.windows10 && ShellSettings.alignment !== "left"
            const gap = ShellSettings.windows10 ? 0 : ShellTokens.flyoutGap
            return BarEdge.place(edge, { x: 0, y: 0, width: popup.spaceWidth, height: popup.spaceHeight }, 0, gap,
                                 frame.item.width, frame.item.height, centred ? "centre" : "anchorStart", button,
                                 ShellSettings.windows10 ? 0 : ShellTokens.edgeMargin)
        }
        x: {
            if (edgePlace)
                return edgePlace.x
            const w = frame.item ? frame.item.width : 0
            if (ShellSettings.windows10 || ShellSettings.alignment === "left") {
                const b = popup.button
                return b ? Math.max(0, b.x - (popup.screen ? popup.screen.virtualX : 0)) : ShellTokens.edgeMargin
            }
            return Math.round((popup.spaceWidth - w) / 2)
        }
        y: edgePlace ? edgePlace.y
                     : popup.spaceHeight - (frame.item ? frame.item.height : 0) - (ShellSettings.windows10 ? 0 : ShellTokens.flyoutGap)
    }

    function show(mode, item) {
        backend.active = true
        const at = item ? item.mapToGlobal(0, 0) : null
        button = at ? Qt.rect(at.x, at.y, item.width, item.height) : null
        const f = frame.item
        if (!f)
            return
        // the panel is sized for the screen beside or under the bar
        const side = ShellTokens.barVertical
        f.edge = ShellTokens.barEdge
        f.screenWidth = (screen ? screen.width : 1280) - (side ? ShellTokens.taskbarHeight : 0)
        f.screenHeight = screen ? screen.height : 800
        f.panelHeight = side ? 0 : ShellTokens.taskbarHeight
        f.reset(mode, "")
        f.present()
        visible = true
        requestActivate()
    }
    function close() {
        const f = frame.item
        if (!visible || !f)
            return
        if (f.presenting) {
            f.presenting = false
            visible = false
        }
        f.shown = false
    }
    function toggle(mode, button) {
        if (open && this.mode === mode)
            close()
        else if (open)
            frame.item.reset(mode, "")
        else
            show(mode, button)
    }
}
