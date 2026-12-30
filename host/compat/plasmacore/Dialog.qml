// What the menus and the window previews of raye-shell are drawn in: a window
// with a place on the screen, `x` and `y` over all screens. Plasma's own asks
// KWin for that; every other compositor would put it in the middle. Here it is
// a layer surface, held by its top left corner.
import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell
import org.raye.desktop

Window {
    id: dialog

    // Plasma's values
    enum WindowType { Normal, Dock, DialogWindow, PopupMenu, Tooltip, Notification, OnScreenDisplay, CriticalNotification, AppletPopup }
    enum BackgroundHints { NoBackground, StandardBackground, SolidBackground }

    property int location: 0
    property int type: 0
    property int backgroundHints: 0
    property bool hideOnWindowDeactivate: false
    property Item mainItem: null

    color: "transparent"
    flags: Qt.FramelessWindowHint
    visible: false
    // declared in an item: without this Qt waits for that item's window
    transientParent: null

    onMainItemChanged: {
        if (!mainItem)
            return
        mainItem.parent = contentItem
        fit()
    }
    function fit() {
        if (mainItem && mainItem.width > 0 && mainItem.height > 0) {
            width = Math.ceil(mainItem.width)
            height = Math.ceil(mainItem.height)
        }
    }
    readonly property Connections follow: Connections {
        target: dialog.mainItem
        function onWidthChanged() { dialog.fit() }
        function onHeightChanged() { dialog.fit() }
    }

    // the screen it is on is chosen before it shows; a surface cannot change it
    function place() {
        if (!visible) {
            const on = Qt.application.screens.find(s => x >= s.virtualX && x < s.virtualX + s.width && y >= s.virtualY && y < s.virtualY + s.height)
            if (on && on !== screen)
                screen = on
        }
        Views.setLayerCorner(dialog.LayerShell.Window, Qt.point(x - (screen ? screen.virtualX : 0), y - (screen ? screen.virtualY : 0)))
    }
    onXChanged: place()
    onYChanged: place()
    Component.onCompleted: place()

    LayerShell.Window.scope: "raye-menu"
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: (flags & Qt.WindowDoesNotAcceptFocus) ? LayerShell.Window.KeyboardInteractivityNone
                                                                                   : LayerShell.Window.KeyboardInteractivityOnDemand

    onActiveChanged: if (!active && visible && hideOnWindowDeactivate) visible = false
}
