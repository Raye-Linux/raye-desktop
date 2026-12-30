// The Raye taskbar on one screen: Start, Search and the apps in the
// middle (the same row as Plasma's, from the Start and taskbar applets),
// quick settings and the clock on the right.
import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell
import org.raye.desktop
import org.raye.shell
import "shelllogic.js" as Logic

Window {
    id: panel

    property var shell
    property bool main: true
    readonly property Item startButton: startRow.item ? startRow.item.startButton : null
    readonly property Item taskBarItem: taskBar.item
    property Item trayArrow: null

    // Automatically hide: the surface shrinks to a strip that still gets the
    // pointer, and grows back when it comes (or a flyout opens)
    property bool pointerOn: false
    readonly property bool popupOpen: !!shell && (keys > 0 || shell.menuOpen || (openedHere && (shell.startOpen || shell.quickOpen || shell.centreOpen || shell.trayOpen)))
    // Start and the others open from one taskbar at a time
    readonly property bool openedHere: !!shell && shell.flyoutPanel === panel
    readonly property bool hidden: Logic.barHidden(ShellSettings.autoHide, pointerOn, popupOpen)
    // read as panel.<name> by the bar's rows: they belong to the window, not
    // to the inner bar item
    readonly property int rightWidth: right.width + endMargin
    // on a side the quick settings and the clock end the column instead
    readonly property int rightHeight: right.height + endMargin
    // the strip that shows the desktop goes up to the corner
    readonly property int endMargin: ShellSettings.showDesktopCorner ? 0 : ShellTokens.edgeMargin
    readonly property int groupWidth: (startRow.item ? startRow.item.width : 0) + (taskBar.item ? taskBar.item.rowWidth : 0)
    // the screen edge the bar sits on ([Taskbar] Position); on a side the
    // buttons are stacked from the top, as Windows 10 does
    readonly property string edge: ShellTokens.barEdge
    readonly property bool vertical: ShellTokens.barVertical
    // centre works in both looks: in the Windows 10 one too, when chosen
    readonly property bool centred: !vertical && ShellSettings.alignment !== "left"
    // how thick the surface is (a strip when hidden)
    readonly property int thickness: Logic.surfaceHeight(ShellTokens.taskbarHeight, hidden)

    width: vertical ? thickness : (screen ? screen.width : 1280)
    height: vertical ? (screen ? screen.height : 800) : thickness
    color: "transparent"
    flags: Qt.FramelessWindowHint
    // what a screen reader calls it
    title: i18nd("raye_desktop", "Taskbar")
    visible: true

    // the name the window manager knows a taskbar by: Win+D leaves it
    LayerShell.Window.scope: "dock"
    // layer-shell-qt places the surface on the screen under the window's
    // position: `screen` alone (and LayerShell.Window.screen, which takes a
    // QScreen, not QML's screen info) left every taskbar on the first screen
    // and what opens over a button asks this window where it is
    x: screen ? screen.virtualX + (edge === "right" ? screen.width - width : 0) : 0
    y: screen ? screen.virtualY + (edge === "bottom" ? screen.height - height : 0) : 0
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    LayerShell.Window.anchors: edge === "top" ? (LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight)
                             : edge === "left" ? (LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom)
                             : edge === "right" ? (LayerShell.Window.AnchorRight | LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom)
                             : (LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight)
    // over the taskbar of a shell that crashed, until this one is drawn: with
    // room of its own it would sit above it
    LayerShell.Window.exclusionZone: LastPicture.held ? -1 : Logic.exclusiveZone(ShellTokens.taskbarHeight, ShellSettings.autoHide)
    property bool drawn: false
    onFrameSwapped: if (!drawn && startRow.item && taskBar.item) drawn = true
    onDrawnChanged: shell.takeOver()
    Connections {
        target: LastPicture
        // the window manager hears of the room with the next picture
        function onHeldChanged() { panel.update() }
    }
    // Win+T: takes the keys, then only holds them until a window is picked
    // 0 none, 1 asked for, 2 has them
    property int keys: 0
    LayerShell.Window.keyboardInteractivity: keys === 1 ? LayerShell.Window.KeyboardInteractivityExclusive
                                           : keys === 2 ? LayerShell.Window.KeyboardInteractivityOnDemand
                                                        : LayerShell.Window.KeyboardInteractivityNone
    // the window manager hears of it with the next picture: draw one
    onKeysChanged: update()
    onActiveChanged: keys = active && keys > 0 ? 2 : 0
    function takeKeys() {
        if (!taskBar.item)
            return
        keys = 1
        taskBar.item.takeFocus()
    }

    function openTasks() {
        if (startRow.item && tasks.rows)
            panel.shell.openTaskView(startRow.item, tasks.rows)
    }

    HoverHandler {
        id: hover
        onHoveredChanged: {
            if (hovered) { leave.stop(); panel.pointerOn = true }
            else leave.restart()
        }
    }
    // a short grace, so a pointer crossing the edge does not flicker the bar
    Timer { id: leave; interval: 500; onTriggered: panel.pointerOn = false }

    // the bar itself keeps its full height; the window clips it when hidden
    Item {
        id: bar
        width: panel.vertical ? ShellTokens.taskbarHeight : parent.width
        height: panel.vertical ? parent.height : ShellTokens.taskbarHeight
        // against the screen edge: the window clips the rest when hidden
        x: panel.edge === "right" ? parent.width - width : 0
        y: panel.edge === "bottom" ? parent.height - height : 0
        opacity: panel.hidden ? 0.01 : 1
        Behavior on opacity { NumberAnimation { duration: ShellTokens.durationFast } }

        Rectangle {
            id: glass
            anchors.fill: parent
            // solid when nothing blurs what is behind
            color: shade.item ? "transparent" : blur.active ? ShellTokens.taskbar : Qt.alpha(ShellTokens.taskbar, 1)
            BlurBehind {
                id: blur
                item: glass
            }
            // what the look paints it with, when this raye-shell has it
            Loader {
                id: shade
                anchors.fill: parent
                sourceComponent: Qt.createComponent("org.raye.shell", "BarBackground")
                Binding { target: shade.item; property: "edge"; value: panel.edge; when: shade.item !== null }
                Binding { target: shade.item; property: "frosted"; value: blur.active; when: shade.item !== null }
            }
            // the 1 px light line on the side that faces the screen
            Rectangle {
                visible: ShellTokens.windows7 !== true // it has its own
                x: panel.edge === "left" ? parent.width - width : 0
                y: panel.edge === "top" ? parent.height - height : 0
                width: panel.vertical ? 1 : parent.width
                height: panel.vertical ? parent.height : 1
                color: Qt.alpha("#ffffff", ShellTokens.taskbarDark ? 0.08 : 0.5)
            }
        }

        TaskController {
            id: tasks
            extras: panel.shell ? panel.shell.taskExtras : null
            showPins: panel.main || ShellSettings.multiDisplayApps === "all"
            // "Where the window is open", and the main taskbar has them all or not
            onlyScreen: panel.screen && (ShellSettings.multiDisplayApps === "open" || (ShellSettings.multiDisplayApps === "main-and-open" && !panel.main))
                        ? Qt.rect(panel.screen.virtualX, panel.screen.virtualY, panel.screen.width, panel.screen.height) : Qt.rect(0, 0, 0, 0)
            grouped: !(taskBar.item && taskBar.item.labels)
        }

        Grid {
            id: group
            objectName: "barGroup"
            // one column on a side, else one row (never both set, so no step between)
            columns: panel.vertical ? 1 : 100
            x: panel.vertical ? 0
             : panel.centred ? Logic.centredStart(panel.width, panel.groupWidth, panel.rightWidth, ShellTokens.edgeMargin)
                             : (ShellSettings.windows10 ? 0 : ShellTokens.edgeMargin)
            y: panel.vertical && !ShellSettings.windows10 ? ShellTokens.edgeMargin : 0
            Behavior on x { NumberAnimation { duration: ShellTokens.durationNormal; easing: Motion.pointToPoint } }

            Loader {
                id: startRow
                // both sizes always set: a size left undefined would keep the
                // one the row had on the other edge (only Start would show
                // after a live move from the bottom to a side)
                width: panel.vertical ? bar.width : (item ? item.implicitWidth : 0)
                height: panel.vertical ? (item ? item.implicitHeight : 0) : bar.height
                source: Views.url("org.raye.start", "StartRow.qml")
                // Restart the shell if its taskbar could not load.
                onStatusChanged: if (status === Loader.Error) Qt.exit(1)
                onLoaded: {
                    item.startClicked.connect(() => panel.shell.toggle("start", panel))
                    item.searchClicked.connect(() => panel.shell.toggle("search", panel))
                    item.taskViewClicked.connect(panel.openTasks)
                    item.quickLinksRequested.connect(() => panel.shell.openQuickLinks(panel))
                }
                Binding {
                    target: startRow.item
                    property: "quickLinksOpen"
                    value: panel.shell.menuOpen
                    when: startRow.item !== null
                }
                Binding {
                    target: startRow.item
                    property: "expanded"
                    value: panel.openedHere && panel.shell.startOpen
                    when: startRow.item !== null
                }
                // Start or Search shows as the one that is open
                Binding {
                    target: startRow.item
                    property: "mode"
                    value: panel.shell.startMode
                    when: startRow.item !== null
                }
            }

            Loader {
                id: taskBar
                height: panel.vertical ? Math.max(ShellTokens.buttonPitch, bar.height - panel.rightHeight - group.y
                                                  - (startRow.item ? startRow.item.height : 0) - ShellTokens.edgeMargin)
                                       : bar.height
                // the room there is, wherever the row is in it now
                width: panel.vertical ? bar.width
                                      : Math.max(ShellTokens.buttonPitch, panel.width - panel.rightWidth - ShellTokens.edgeMargin
                                                 - (startRow.item ? startRow.item.width : 0) - ShellTokens.edgeMargin)
                source: Views.url("org.raye.taskbar", "TaskBar.qml")
                // Restart the shell if its taskbar could not load.
                onStatusChanged: if (status === Loader.Error) Qt.exit(1)
                onLoaded: {
                    item.model = tasks.rows
                    item.controller = tasks
                    item.groupedWithStart = true
                    item.badgeCounts = Qt.binding(() => panel.shell.taskExtras.badges)
                    item.emptyMenuRequested.connect((x, y) => panel.shell.openTaskbarMenu(item, x))
                    item.escaped.connect(() => panel.keys = 0)
                }
            }
        }

        // at the end of the bar: right, or at the bottom of a column
        Grid {
            id: right
            objectName: "barEnd"
            // one column on a side, else one row of what shows
            columns: panel.vertical ? 1 : Math.max(1, visibleChildren.length)
            verticalItemAlignment: Grid.AlignVCenter
            horizontalItemAlignment: Grid.AlignHCenter
            x: panel.vertical ? Math.round((bar.width - width) / 2) : bar.width - width - panel.endMargin
            y: panel.vertical ? bar.height - height - panel.endMargin : Math.round((bar.height - height) / 2)
            spacing: 2

            TrayButton {
                open: panel.openedHere && panel.shell.trayOpen
                drives: panel.shell.drives
                drivesOpen: panel.shell.drivesOpen
                onDrivesClicked: button => panel.shell.openDrives(button)
                onArrowClicked: panel.shell.toggle("tray", panel)
                onMenuWanted: (key, button) => panel.shell.showTrayMenu(key, button)
                onOpened: (key, button) => panel.shell.expectTrayMenu(key, button)
                Component.onCompleted: panel.trayArrow = arrow
            }

            Loader {
                id: pill
                source: Views.url("org.raye.quicksettings", "QuickPill.qml")
                onLoaded: {
                    item.backend = Qt.binding(() => panel.shell.system)
                    item.clicked.connect(() => panel.shell.toggle("quick", panel))
                }
                Binding {
                    target: pill.item
                    property: "selected"
                    value: panel.openedHere && panel.shell.quickOpen && !panel.shell.actionCenter
                    when: pill.item !== null
                }
            }

            Loader {
                id: clock
                // read again when the bar turns: its labels keep their old places
                readonly property bool turned: panel.vertical
                onTurnedChanged: { active = false; active = true }
                width: panel.vertical ? bar.width : (item ? item.implicitWidth : 0)
                height: panel.vertical ? (item ? item.implicitHeight : 0) : bar.height
                source: Views.url("org.raye.clock", "ClockArea.qml")
                onLoaded: {
                    item.now = Qt.binding(() => panel.shell.now)
                    item.twentyFour = Qt.binding(() => panel.shell.twentyFour)
                    item.longDate = Qt.binding(() => panel.shell.now.toLocaleDateString(Qt.locale(), Locale.LongFormat))
                    item.unreadCount = Qt.binding(() => panel.shell.unreadCount)
                    item.doNotDisturb = Qt.binding(() => panel.shell.doNotDisturb)
                    item.focusFraction = Qt.binding(() => panel.shell.focusFraction)
                    item.bellApart = Qt.binding(() => panel.shell.actionCenter)
                    item.centreOpen = Qt.binding(() => panel.openedHere && panel.shell.centreOpen)
                    item.actionCenterOpen = Qt.binding(() => panel.openedHere && panel.shell.actionCenter && panel.shell.quickOpen)
                    item.clockClicked.connect(() => panel.shell.toggle("centre", panel))
                    item.bellClicked.connect(() => panel.shell.toggle("quick", panel))
                    item.menuRequested.connect(button => panel.shell.openClockMenu(button))
                }
            }
        }
    }
}
