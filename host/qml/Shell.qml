// The Raye desktop shell on KWin: a taskbar and a wallpaper on every screen,
// one Start, one quick settings panel, one notification centre, the toasts
// and the volume display.
import QtQuick
import QtQuick.Window
import org.kde.notificationmanager as NotificationManager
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
    readonly property int unreadCount: history.unreadNotificationsCount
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

    NotificationManager.Notifications {
        id: history
        showExpired: true
        showDismissed: true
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
            onMenuWanted: (x, y) => {
                const first = walls.objectAt(0)
                if (first && first.icons)
                    first.icons.openMenu(x, y, contentItem)
            }
            onDropped: (event, area) => {
                const first = walls.objectAt(0)
                if (first && first.icons)
                    first.icons.takeDrop(event, area)
            }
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
        badgeModel: history
        calendarOnly: desktopShell.actionCenter
    }
    // The clock applet's own pop-ups, on the first screen. After the quick
    // settings: opened the other way round, plasma-pa does not tell them
    // which speaker is in use, and the volume is missing from the taskbar.
    Loader {
        id: toasts
        active: systemLoader.status === Loader.Ready || systemLoader.status === Loader.Error
        readonly property var panel: panels.count > 0 ? panels.objectAt(0) : null
        source: Views.url("org.raye.clock", "toasts/Toasts.qml")
        onLoaded: {
            item.screenGeometry = Qt.binding(() => {
                const s = panel ? panel.screen : null
                return s ? Qt.rect(s.virtualX, s.virtualY, s.width, s.height) : Qt.rect(0, 0, 0, 0)
            })
            item.panelTop = Qt.binding(() => panel ? panel.y : 0)
            item.centreOpen = Qt.binding(() => centre.open || (desktopShell.actionCenter && quick.open))
            item.doNotDisturb = Qt.binding(() => centre.doNotDisturb)
            item.window = Qt.binding(() => panel)
        }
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
                                    || drivesOpen || false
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
        function desktop() { Launcher.invokeShortcut("kwin", "Show Desktop") }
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

    // --- what waits until the desktop is up: drives and the clipboard ----------

    property QtObject drives: null
    // the clipboard's history (Win+V), which also keeps what an app copied
    // once that app is closed
    property QtObject clipboard: null
    Timer {
        running: true
        interval: 3000
        onTriggered: {
            desktopShell.drives = Devices.drives
            const made = Qt.createComponent("org.kde.plasma.private.clipboard", "KlipperInterface")
            if (made.status === Component.Ready)
                desktopShell.clipboard = made.createObject(desktopShell)
            else
                console.warn("no clipboard history:", made.errorString())
        }
    }
    Loader {
        id: drivesMenu
        active: false
        sourceComponent: PanelMenu {}
    }
    Component { id: menuRow; RayeMenuItem {} }
    Component { id: menuLine; RayeMenuSeparator {} }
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
        function onToggle(what) { desktopShell.toggle(what, null) }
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

    // --- keys ----------------------------------------------------------------
    // The same actions, under the same names, as on Plasma: a key changed in
    // Settings works in both desktops.
    component Key: GlobalShortcut {
        property string opens
        onActivated: desktopShell.toggle(opens, null)
    }
    // the lone Win key: Plasma's own action for it, which the user may have moved
    Key {
        name: "activate application launcher"
        text: i18nd("plasmashell", "Activate Application Launcher")
        sequence: "Meta; Alt+F1"
        opens: "start"
    }
    Key {
        name: "raye-start"
        text: i18nd("raye_shell_start", "Open Start")
        sequence: "Ctrl+Esc"
        opens: "start"
    }
    Key {
        name: "raye-search"
        text: i18nd("raye_shell_start", "Open Search")
        sequence: "Meta+S"
        opens: "search"
    }
    Key {
        name: "raye-search-q"
        text: i18nd("raye_shell_start", "Open Search (second shortcut)")
        sequence: "Meta+Q"
        opens: "search"
    }
    GlobalShortcut {
        name: "raye-quick-links"
        text: i18nd("raye_shell_start", "Open the quick link menu")
        sequence: "Meta+X"
        onActivated: desktopShell.openQuickLinks(null)
    }
    GlobalShortcut {
        name: "raye-focus-taskbar"
        text: i18nd("raye_shell_taskbar", "Move the focus to the taskbar")
        sequence: "Meta+T"
        onActivated: {
            const p = desktopShell.activePanel()
            if (p)
                p.takeKeys()
        }
    }
    Key {
        name: "raye-quick-settings"
        text: i18nd("raye_shell_quicksettings", "Open quick settings")
        sequence: "Meta+A"
        opens: "quick"
    }
    Key {
        name: "raye-notifications"
        text: i18nd("raye_shell_clock", "Notifications")
        sequence: "Meta+N"
        opens: desktopShell.actionCenter ? "quick" : "centre"
    }
    Instantiator {
        model: 9
        delegate: GlobalShortcut {
            required property int index
            name: "activate task manager entry " + (index + 1)
            text: i18nd("plasmashell", "Activate Task Manager Entry %1", index + 1)
            sequence: "Meta+" + (index + 1)
            onActivated: {
                const p = desktopShell.activePanel()
                if (p && p.taskBarItem)
                    p.taskBarItem.activateTaskAtIndex(index)
            }
        }
    }
}
