// The picture behind the windows, one per screen, on the background layer,
// and the icons on the first one.
import QtQuick
import QtQuick.Window
import org.kde.draganddrop as DragDrop
import org.kde.layershell as LayerShell
import org.raye.desktop
import org.raye.shell
import "shelllogic.js" as Logic

Window {
    id: wall

    property int screenIndex: 0
    readonly property Item icons: iconsLoader.item
    // a right-click where there are no icons to answer it
    signal menuWanted(real x, real y)
    // files dropped there
    signal dropped(var event, Item area)
    readonly property size pixels: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
    // the picture or colour picked for the Plasma desktop, else Raye's own
    readonly property var picked: Views.background(screenIndex, pixels, Views.backgroundRevision)

    width: screen ? screen.width : 1280
    height: screen ? screen.height : 800
    // the picture of a shell that crashed shows through until ours is loaded
    color: picked.color !== undefined ? picked.color : LastPicture.held ? "transparent" : "#0e0a17"
    property bool drawn: false
    onFrameSwapped: if (!drawn && picture.status !== Image.Loading) { drawn = true; update() }
    flags: Qt.FramelessWindowHint
    // what a screen reader calls it
    title: i18nd("raye_desktop", "Desktop")
    visible: true

    // the name the window manager knows the desktop by: Win+D shows it
    LayerShell.Window.scope: "desktop"
    // layer-shell-qt places the surface on the screen under the window's
    // position: `screen` alone (and LayerShell.Window.screen, which takes a
    // QScreen, not QML's screen info) left every taskbar on the first screen
    x: screen ? screen.virtualX : 0
    y: screen ? screen.virtualY : 0
    LayerShell.Window.layer: LayerShell.Window.LayerBackground
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
                               | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    // under the taskbar too
    LayerShell.Window.exclusionZone: -1
    // A click on the desktop gives its icons the keys, and closes what is
    // open. Asked for once it is
    // there: a surface that appears with it takes them from the open window.
    LayerShell.Window.keyboardInteractivity: drawn ? LayerShell.Window.KeyboardInteractivityOnDemand
                                                       : LayerShell.Window.KeyboardInteractivityNone

    // a slideshow: the step comes from the time, so every screen shows the
    // same picture and a restart does not change it
    readonly property int seconds: picked.seconds || 0
    property real step: 0
    onSecondsChanged: turn.arm()
    Timer {
        id: turn
        onTriggered: arm()
        function arm() {
            stop()
            if (wall.seconds <= 0)
                return
            const length = wall.seconds * 1000, now = Date.now()
            wall.step = Math.floor(now / length)
            interval = length - now % length + 50
            start()
        }
    }

    Image {
        id: picture
        anchors.fill: parent
        fillMode: wall.picked.fillMode ?? Image.PreserveAspectCrop
        asynchronous: true
        cache: false
        visible: wall.picked.color === undefined
        // tiled and centred pictures keep their own size
        sourceSize: fillMode <= Image.PreserveAspectCrop ? wall.pixels : undefined
        source: wall.picked.slides !== undefined ? Views.slide(wall.picked.slides, wall.step, wall.picked.shuffle)
              : wall.picked.source !== undefined ? wall.picked.source : Views.wallpaper(wall.pixels)
    }

    MouseArea {
        anchors.fill: parent
        enabled: !iconsLoader.active
        acceptedButtons: Qt.RightButton
        onPressed: event => wall.menuWanted(event.x, event.y)
    }
    DragDrop.DropArea {
        id: dropArea
        anchors.fill: parent
        enabled: !iconsLoader.active
        preventStealing: true
        onDrop: event => wall.dropped(event, dropArea)
    }

    // on the first screen
    Loader {
        id: iconsLoader
        readonly property rect free: Logic.freeArea(wall.width, wall.height, ShellTokens.barEdge,
                                                    ShellSettings.autoHide ? 0 : ShellTokens.taskbarHeight)
        active: wall.screenIndex === 0
        asynchronous: true
        focus: true
        x: free.x
        y: free.y
        width: free.width
        height: free.height
        source: "DesktopIcons.qml"
    }
}
