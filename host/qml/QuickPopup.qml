// Quick settings: the Raye panel (network, volume, brightness, battery and
// the toggles) of the quick settings applet, bottom right above the clock.
import QtQuick
import org.raye.desktop
import org.raye.shell

Flyout {
    id: popup

    property var system
    layerName: "raye-quick"
    title: i18nd("raye_shell_quicksettings", "Quick settings")
    content: frame.item
    box: Qt.rect(frame.x, frame.y, frame.width, frame.height)
    readonly property bool open: visible
    // the Windows 10 look: the whole side of the screen, against its edges
    readonly property bool fullSide: !!panelLoader.item && panelLoader.item.actionCenter

    // how far it reaches from the taskbar's side, for the notifications; the
    // panel's own height, for its frame may keep more
    readonly property int taken: !open || fullSide || !frame.item ? 0
                                 : ShellTokens.barEdge === "top" ? frame.y + panelLoader.height - frame.m
                                 : spaceHeight - frame.y - panelLoader.y - frame.m

    onOutsideClicked: close()

    Loader {
        id: frame
        focus: true
        source: Views.url("org.raye.quicksettings", "PanelFrame.qml")
        // the cards 12 px from the far corner of the free screen, on the bar's
        // side (the compositor keeps this window off the bar's own edge)
        readonly property int m: frame.item && frame.item.panel ? frame.item.panel.margin || 0 : 0
        readonly property var at: BarEdge.place(ShellTokens.barEdge, { x: 0, y: 0, width: popup.spaceWidth, height: popup.spaceHeight },
                                                0, popup.fullSide ? 0 : ShellTokens.flyoutGap, width - 2 * m, height - 2 * m, "end", null,
                                                popup.fullSide ? 0 : 12)
        x: at.x - m
        y: at.y - m
        onLoaded: item.outsideClicked.connect(popup.close)
    }
    Loader {
        id: panelLoader
        active: false
        parent: frame.item
        focus: true
        source: Views.url("org.raye.quicksettings", "QuickPanel.qml")
        y: frame.item && ShellTokens.barEdge !== "top" ? frame.item.height - height : 0
        onLoaded: {
            item.backend = Qt.binding(() => popup.system)
            item.availableHeight = Qt.binding(() => popup.spaceHeight)
            item.requestClose.connect(popup.close)
            item.closed.connect(() => popup.visible = false)
            item.openSettings.connect(page => Launcher.openSettings(page))
            item.launch.connect(desktopId => Launcher.launch(desktopId))
            frame.item.panel = item
        }
    }

    function show() {
        panelLoader.active = true
        if (!panelLoader.item)
            return
        panelLoader.item.shown = true
        visible = true
        requestActivate()
        // the frame would keep the keys, and Esc with them
        panelLoader.item.forceActiveFocus()
    }
    function close() {
        if (visible && panelLoader.item)
            panelLoader.item.shown = false
    }
    function toggle() {
        if (visible)
            close()
        else
            show()
    }
}
