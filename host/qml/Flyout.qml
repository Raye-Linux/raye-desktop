// A window of the shell above everything but the taskbar: Start, quick
// settings, the notification centre. It covers the whole screen above the
// taskbar (KWin keeps it off the taskbar's reserved edge), its empty
// part is transparent, and a click there closes it, the way a click
// outside a flyout does on Windows.
import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell
import org.raye.desktop

Window {
    id: flyout

    property string layerName: "raye-start"
    // a click outside `content`
    signal outsideClicked()
    property Item content: null

    // for the start: the window manager gives it the free part of its screen,
    // and a size bound to the screen would come back over that one
    width: 1280
    height: 800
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
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
                               | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.exclusionZone: 0
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.wantsToBeOnActiveScreen: true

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
