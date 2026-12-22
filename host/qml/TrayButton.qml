// The tray on the taskbar: the arrow that opens the icons, and before it the
// icons that ask for attention. Nothing at all when no program has an icon.
import QtQuick
import org.kde.kirigami as Kirigami
import org.raye.desktop
import org.raye.shell

import "shelllogic.js" as Logic

Grid {
    id: tray

    property bool open: false
    property QtObject drives: null
    property bool drivesOpen: false
    readonly property bool hasDrives: drives !== null && drives.hasDevices
    signal arrowClicked()
    signal drivesClicked(Item button)
    signal menuWanted(string key, Item button)
    signal opened(string key, Item button)

    // new only when a program comes or goes: a changed icon keeps its button
    readonly property string onBar: Logic.trayOnBar(Tray.items).map(i => i.key).join("\n")

    readonly property alias arrow: arrow

    columns: ShellTokens.barVertical ? 1 : 100
    visible: Tray.items.length > 0 || hasDrives

    Repeater {
        model: tray.onBar === "" ? [] : tray.onBar.split("\n")
        delegate: TrayIcon {
            required property string modelData
            key: modelData
            width: ShellTokens.barVertical ? ShellTokens.buttonSize : 32
            onMenuWanted: (key, button) => tray.menuWanted(key, button)
            onOpened: (key, button) => tray.opened(key, button)
        }
    }

    // the drives that can be taken out, as long as there is one
    PanelButton {
        id: drivesButton
        width: ShellTokens.barVertical ? ShellTokens.buttonSize : 32
        height: ShellTokens.barVertical ? 32 : ShellTokens.buttonSize
        visible: tray.hasDrives
        selected: tray.drivesOpen
        toolTipText: tray.drivesOpen ? "" : Accessible.name
        Accessible.name: i18nd("raye_shell_devices", "Safely Remove Hardware and Eject Media")
        onClicked: tray.drivesClicked(drivesButton)
        TapHandler {
            acceptedButtons: Qt.RightButton
            onTapped: tray.drivesClicked(drivesButton)
        }

        Kirigami.Icon {
            anchors.centerIn: parent
            width: 16
            height: 16
            source: "drive-removable-media"
        }
    }

    PanelButton {
        id: arrow
        width: ShellTokens.barVertical ? ShellTokens.buttonSize : 28
        height: ShellTokens.barVertical ? 28 : ShellTokens.buttonSize
        visible: Logic.trayInFlyout(Tray.items).length > 0
        selected: tray.open
        toolTipText: tray.open ? "" : i18nd("raye_desktop", "Show hidden icons")
        Accessible.name: i18nd("raye_desktop", "Show hidden icons")
        onClicked: tray.arrowClicked()

        Kirigami.Icon {
            anchors.centerIn: parent
            width: 16
            height: 16
            source: tray.open ? "arrow-down" : "arrow-up"
            color: ShellTokens.taskbarText
            isMask: true
        }
    }
}
