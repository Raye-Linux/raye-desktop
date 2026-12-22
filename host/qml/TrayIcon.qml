// One program's icon, on the taskbar or in the flyout of the arrow: a click
// opens the program, a right click its menu.
import QtQuick
import org.kde.kirigami as Kirigami
import org.raye.desktop
import org.raye.shell

PanelButton {
    id: button

    required property string key
    readonly property var item: Tray.items.find(i => i.key === key) || ({ key: key, title: "", tooltip: "", icon: "" })
    // the menu is to open: { key, button }
    signal menuWanted(string key, Item button)
    // opened: its menu may come as the answer
    signal opened(string key, Item button)

    toolTipText: item.tooltip
    Accessible.name: item.title || i18nd("raye_desktop", "App without a name")
    Accessible.description: item.tooltip

    onClicked: {
        if (item.menuOnly) {
            menuWanted(item.key, button)
        } else {
            Tray.activate(item.key, button)
            opened(item.key, button)
        }
    }

    function openMenu() {
        if (item.hasMenu) {
            menuWanted(item.key, button)
        } else {
            Tray.contextMenu(item.key, button)
            opened(item.key, button)
        }
    }

    Kirigami.Icon {
        anchors.centerIn: parent
        width: 16
        height: 16
        source: button.item.icon
        fallback: "application-x-executable"
        active: button.hovered
    }

    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: button.openMenu()
    }
    TapHandler {
        acceptedButtons: Qt.MiddleButton
        onTapped: Tray.secondary(button.item.key, button)
    }
    Keys.onMenuPressed: openMenu()
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => Tray.scroll(button.item.key, event.angleDelta.y)
    }
}
