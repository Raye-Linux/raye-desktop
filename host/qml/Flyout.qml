// A window of the shell above everything but the taskbar: Start, quick
// settings, the notification centre. What is on it is placed in `space`,
// the whole screen but the taskbar; the window itself is only as large as
// `box`, for its pictures cost memory by the size (33 MB each at 4K). It
// closes when another window takes the keys.
import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell
import org.raye.desktop
import org.raye.shell

import "shelllogic.js" as Logic

Window {
    id: flyout

    property string layerName: "raye-start"
    // a click outside `content`
    signal outsideClicked()
    property Item content: null
    // the part of the space that is used, without its shadow
    property rect box: Qt.rect(0, 0, spaceWidth, spaceHeight)
    default property alias parts: space.data
    readonly property rect free: Logic.freeArea(screen ? screen.width : 1280, screen ? screen.height : 800,
                                                ShellTokens.barEdge, ShellTokens.taskbarHeight)
    readonly property int spaceWidth: free.width
    readonly property int spaceHeight: free.height
    readonly property rect crop: Logic.flyoutCrop(box, spaceWidth, spaceHeight, ShellTokens.barEdge)

    width: crop.width
    height: crop.height
    // where it is, for the menus that open from it
    x: (screen ? screen.virtualX : 0) + free.x + crop.x
    y: (screen ? screen.virtualY : 0) + free.y + crop.y
    readonly property point corner: Qt.point(free.x + crop.x, free.y + crop.y)
    onCornerChanged: Views.setLayerCorner(flyout.LayerShell.Window, corner)
    Component.onCompleted: Views.setLayerCorner(flyout.LayerShell.Window, corner)
    color: "transparent"
    flags: Qt.FramelessWindowHint
    visible: false
    // declared inside the shell's Item: without this Qt waits for that
    // item's window, which never shows, before showing this one
    transientParent: null

    // closed for a minute: its drawing memory goes, up to 40 MiB each,
    // unless it must always open at once
    property bool alwaysReady: false
    property bool ready: false
    onVisibleChanged: if (visible) { ready = true; Views.keepReady(flyout, true) }
    Timer {
        interval: 60000
        running: flyout.ready && !flyout.visible && !flyout.alwaysReady
        onTriggered: { flyout.ready = false; Views.keepReady(flyout, false) }
    }

    LayerShell.Window.scope: layerName
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    // placed from the corner of the screen, whatever the taskbar reserves
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityOnDemand

    // another window has the keys; not one of its own menus
    onActiveChanged: if (!active && visible) left.restart()
    Timer {
        id: left
        interval: 50
        onTriggered: if (flyout.visible && !Views.hasFocus(flyout)) flyout.outsideClicked()
    }

    Item {
        id: space
        x: -flyout.crop.x
        y: -flyout.crop.y
        width: flyout.spaceWidth
        height: flyout.spaceHeight

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
            onPressed: mouse => {
                const c = flyout.content
                if (!c || !c.contains(c.mapFromItem(this, mouse.x, mouse.y)))
                    flyout.outsideClicked()
                else
                    mouse.accepted = false
            }
        }
    }
}
