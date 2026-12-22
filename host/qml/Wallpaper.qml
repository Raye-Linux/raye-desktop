// The picture behind the windows, one per screen, on the background layer,
// and the icons on the first one.
import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell
import org.raye.desktop
import org.raye.shell
import "shelllogic.js" as Logic

Window {
    id: wall

    property int screenIndex: 0
    readonly property size pixels: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
    // the picture or colour picked for the Plasma desktop, else Raye's own
    readonly property var picked: (Views.backgroundRevision, Views.background(screenIndex, pixels))

    width: screen ? screen.width : 1280
    height: screen ? screen.height : 800
    color: picked.color !== undefined ? picked.color : "#0e0a17"
    flags: Qt.FramelessWindowHint
    visible: true

    LayerShell.Window.scope: "raye-wallpaper"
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
    // a click on the desktop gives its icons the keys
    LayerShell.Window.keyboardInteractivity: icons.active ? LayerShell.Window.KeyboardInteractivityOnDemand
                                                       : LayerShell.Window.KeyboardInteractivityNone

    Image {
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: false
        visible: wall.picked.color === undefined
        sourceSize: wall.pixels
        source: wall.picked.source !== undefined ? wall.picked.source : Views.wallpaper(wall.pixels)
    }

    // on the first screen
    Loader {
        id: icons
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
