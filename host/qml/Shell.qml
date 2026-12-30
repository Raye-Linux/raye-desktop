// The Raye desktop shell on labwc: a taskbar and a wallpaper on every screen,
// one Start, one quick settings panel, one notification centre, the toasts
// and the volume display.
import QtQuick
import QtQuick.Window
import org.raye.desktop
import org.raye.shell

import "shelllogic.js" as Logic

Item {
    id: desktopShell

    visible: false

    property date now: new Date()
    // 12 or 24 hours: Settings' choice, else the region's own clock
    readonly property bool twentyFour: Logic.use24h(ShellSettings.clockUse24h, Qt.locale().timeFormat(Locale.ShortFormat))
    readonly property bool startOpen: start.open
    readonly property string startMode: start.mode
    readonly property bool quickOpen: quick.open
    readonly property bool centreOpen: centre.open
    readonly property bool trayOpen: tray.open || trayMenu.opened
    readonly property int unreadCount: Notifications.unread
    readonly property bool doNotDisturb: centre.doNotDisturb
    readonly property real focusFraction: Logic.focusFraction(centre.focusRemaining, centre.focusMinutes)
    // the Windows 10 look has its notifications over the quick settings
    readonly property bool actionCenter: ShellSettings.windows10 && ShellTokens.barEdge === "bottom"
    // the network, volume and battery state, shared by the pill and the panel
    readonly property var system: systemLoader.item

    // one wake-up a minute, or a second when the seconds show
    readonly property int tick: ShellSettings.clockShowSeconds ? 1000 : 60000
    onTickChanged: clockTimer.arm()
    Timer {
        id: clockTimer
        running: true
        interval: 1000
        onTriggered: arm()
        function arm() {
            desktopShell.now = new Date()
            interval = desktopShell.tick - desktopShell.now.getTime() % desktopShell.tick + 5
            restart()
        }
    }

    Loader {
        id: systemLoader
        asynchronous: true
        source: Views.url("org.raye.quicksettings", "Backend.qml")
    }

    // --- screens -------------------------------------------------------------

    readonly property var screens: Logic.uniqueScreens(Qt.application.screens)

    // everything is drawn: the picture of a shell that crashed can go
    function takeOver() {
        if (!LastPicture.held)
            return
        for (const parts of [panels, walls])
            for (let i = 0; i < screens.length; ++i)
                if (!parts.objectAt(i) || !parts.objectAt(i).drawn)
                    return
        LastPicture.release()
    }

    Instantiator {
        id: panels
        model: desktopShell.screens
        delegate: Panel {
            required property var modelData
            required property int index
            screen: modelData
            shell: desktopShell
            main: index === 0
        }
    }
    Instantiator {
        id: walls
        model: desktopShell.screens
        delegate: Wallpaper {
            required property var modelData
            required property int index
            screen: modelData
            screenIndex: index
            onDrawnChanged: desktopShell.takeOver()
        }
    }

    // the taskbar on the screen in use
    function activePanel() {
        // its place, never the screen itself: QML would delete it later
        const s = ActiveOutput.geometry()
        for (let i = 0; i < panels.count; ++i) {
            const p = panels.objectAt(i)
            if (p && p.screen && p.screen.virtualX === s.x && p.screen.virtualY === s.y)
                return p
        }
        return panels.count > 0 ? panels.objectAt(0) : null
    }

    StartPopup { id: start }
    QuickPopup {
        id: quick
        system: desktopShell.system
        // seen when it opens, and what came in until it closed too
        onOpenChanged: if (desktopShell.actionCenter) centre.markRead()
    }
    CentrePopup {
        id: centre
        now: desktopShell.now
        calendarOnly: desktopShell.actionCenter
    }
    ToastPopup {
        property var panel: panels.count > 0 ? panels.objectAt(0) : null
        screen: panel ? panel.screen : Qt.application.screens[0]
        // by place: two of QML's objects for one screen are never equal
        taken: screen.virtualX === quick.screen.virtualX && screen.virtualY === quick.screen.virtualY ? quick.taken : 0
        space: quick.spaceHeight
        suppressed: centre.open || (desktopShell.actionCenter && quick.open)
    }
    TrayPopup {
        id: tray
        onMenuWanted: (key, button) => desktopShell.showTrayMenu(key, button)
        onOpened: (key, button) => desktopShell.expectTrayMenu(key, button)
    }
    TrayMenu { id: trayMenu }
    function showTrayMenu(key, button) { trayMenu.ask(key, button) }
    function expectTrayMenu(key, button) { trayMenu.expect(key, button) }
    readonly property TaskExtras taskExtras: TaskExtras {}

    // --- the menus of the right button: on Start, on the bar's free space ------

    readonly property bool menuOpen: (quickLinks.item && quickLinks.item.opened) || (barMenu.item && barMenu.item.opened)
                                    || (clockMenu.item && clockMenu.item.opened)
                                    || (taskView.item && taskView.item.opened) || drivesOpen || false
    readonly property bool drivesOpen: drivesMenu.item !== null && drivesMenu.item.opened
    Loader {
        id: quickLinks
        active: false
        source: Views.url("org.raye.start", "QuickLinkMenu.qml")
        onLoaded: item.actions = quickLinkActions
    }
    QtObject {
        id: quickLinkActions
        function launch(id) { Launcher.launch(id) }
        function settings(page) { Launcher.openSettings(page) }
        function search() { desktopShell.toggle("search", null) }
        function desktop() { Core.toggleDesktop() }
        function sessions() { return start.sessions() }
        function power(action) { start.power(action) }
    }
    function closeFlyouts() {
        for (const popup of [start, quick, centre, tray])
            popup.close()
    }
    function openQuickLinks(panel) {
        panel = panel || activePanel()
        closeFlyouts()
        quickLinks.active = true
        if (!panel || !panel.startButton || !quickLinks.item)
            return
        if (quickLinks.item.opened)
            quickLinks.item.close()
        else
            quickLinks.item.open(panel.startButton)
    }
    Loader {
        id: barMenu
        active: false
        sourceComponent: PanelMenu {
            RayeMenuItem {
                text: i18nd("raye_shell_taskbar", "Task Manager")
                icon.name: "utilities-system-monitor"
                onTriggered: Launcher.launch("org.raye.taskmanager.desktop") || Launcher.launch("org.kde.plasma-systemmonitor.desktop")
            }
            RayeMenuSeparator {}
            RayeMenuItem {
                text: i18nd("raye_shell_taskbar", "Taskbar settings")
                icon.name: "configure"
                onTriggered: Launcher.openSettings("personalization/taskbar")
            }
        }
    }
    function openTaskbarMenu(item, x) {
        closeFlyouts()
        barMenu.active = true
        barMenu.item.open(item, x)
    }

    Loader {
        id: clockMenu
        active: false
        sourceComponent: PanelMenu {
            RayeMenuItem {
                text: i18nd("raye_shell_clock", "Adjust date and time")
                icon.name: "view-calendar"
                onTriggered: Launcher.openSettings("time/date-time")
            }
            RayeMenuItem {
                text: i18nd("raye_shell_clock", "Notification settings")
                icon.name: "notifications"
                onTriggered: Launcher.openSettings("system/notifications")
            }
        }
    }
    function openClockMenu(button) {
        closeFlyouts()
        clockMenu.active = true
        clockMenu.item.open(button, button.width / 2)
    }

    // --- what waits until the desktop is up: drives ----------------------------

    property QtObject drives: null
    Timer {
        running: true
        interval: 3000
        onTriggered: {
            desktopShell.drives = Devices
            Devices.start()
        }
    }
    Connections {
        target: Devices
        function onOpened(folder) { Launcher.openUrl(folder) }
    }
    Loader {
        id: drivesMenu
        active: false
        sourceComponent: PanelMenu {}
    }
    Component { id: menuRow; RayeMenuItem {} }
    Component { id: menuLine; RayeMenuSeparator {} }
    Loader {
        id: taskView
        active: false
        sourceComponent: PanelMenu {}
    }
    function openTaskView(button, rows) {
        closeFlyouts()
        taskView.active = true
        const menu = taskView.item
        menu.clear()
        let count = 0
        for (let i = 0; i < rows.count; ++i) {
            for (const win of rows.windowsOf(i)) {
                const entry = menuRow.createObject(null, {
                    text: win.title || rows.desktopId(i) || win.winId,
                    "icon.name": win.icon || "application-x-executable"
                })
                // The taskbar can reorder while the menu is open.
                entry.triggered.connect(() => {
                    for (let row = 0; row < rows.count; ++row) {
                        const child = rows.windowsOf(row).findIndex(w => w.winId === win.winId)
                        if (child >= 0) {
                            rows.activateWindow(row, child)
                            return
                        }
                    }
                })
                menu.addItem(entry)
                ++count
            }
        }
        if (count)
            menu.open(button, button.width / 2)
    }
    function openDrives(button) {
        closeFlyouts()
        drivesMenu.active = true
        const menu = drivesMenu.item
        menu.clear()
        for (const r of drives.rows) {
            const row = r.kind === "separator" ? menuLine.createObject(null)
                      : menuRow.createObject(null, { text: r.text, shortcutText: r.detail, "icon.name": r.kind === "eject" ? "media-eject" : "folder-open" })
            if (r.kind !== "separator")
                row.triggered.connect(() => r.kind === "eject" ? desktopShell.drives.eject(r.udi) : desktopShell.drives.open(r.udi))
            menu.addItem(row)
        }
        menu.open(button)
    }

    OsdPopup {
        id: osd
        system: desktopShell.system
    }

    // the taskbar the open popup belongs to
    property var flyoutPanel: null
    function toggle(what, panel) {
        panel = panel || activePanel()
        const popups = { start: start, search: start, quick: quick, centre: centre, tray: tray }
        const popup = popups[what]
        if (!popup)
            return
        for (const other of [start, quick, centre, tray]) {
            if (other !== popup)
                other.close()
        }
        flyoutPanel = panel
        if (panel)
            popup.screen = panel.screen
        if (popup === start)
            start.toggle(what, panel ? panel.startButton : null)
        else if (popup === tray)
            tray.toggle(panel ? panel.trayArrow : null)
        else
            popup.toggle()
    }

    Connections {
        target: ShellBus
        function onToggle(what) {
            if (what === "desktop") {
                Core.toggleDesktop()
            } else if (what === "clipboard") {
                AppInfo.runAction("org.raye.inputpanel", "Clipboard")
            } else if (what === "quicklinks") {
                desktopShell.openQuickLinks(null)
            } else if (what === "taskbar") {
                const p = desktopShell.activePanel()
                if (p)
                    p.takeKeys()
            } else if (what === "tasks") {
                const p = desktopShell.activePanel()
                if (p)
                    p.openTasks()
            } else if (what === "centre" && desktopShell.actionCenter) {
                desktopShell.toggle("quick", null)
            } else {
                desktopShell.toggle(what, null)
            }
        }
        function onActivateTask(index) {
            const p = desktopShell.activePanel()
            if (p && p.taskBarItem)
                p.taskBarItem.activateTaskAtIndex(index)
        }
        function onOsd(what) {
            const p = desktopShell.activePanel()
            osd.show(what, p ? p.screen : null)
        }
        function onOsdOf(icon, value, screen) {
            const p = desktopShell.activePanel()
            osd.tell(icon, value, desktopShell.screens.find(s => screen.width > 0 && s.virtualX === screen.x && s.virtualY === screen.y)
                                  || (p ? p.screen : null))
        }
    }

}
