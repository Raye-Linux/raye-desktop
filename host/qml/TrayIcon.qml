// One program's icon, on the taskbar or in the flyout of the arrow: a click
// opens the program, a right click its menu.
import QtQuick
import org.kde.kirigami as Kirigami
import org.raye.desktop
import org.raye.shell

PanelButton {
    id: button

    required property var item
    // the menu is to open: { key, button }
    signal menuWanted(string key, Item button)
    signal used()

    toolTipText: item.tooltip
    Accessible.name: item.title
    Accessible.description: item.tooltip

    onClicked: {
        if (item.menuOnly) {
            menuWanted(item.key, button)
        } else {
            Tray.activate(item.key, button)
            used()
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
        onTapped: if (button.item.hasMenu) button.menuWanted(button.item.key, button)
    }
    TapHandler {
        acceptedButtons: Qt.MiddleButton
        onTapped: Tray.secondary(button.item.key, button)
    }
    Keys.onMenuPressed: if (item.hasMenu) menuWanted(item.key, button)
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => Tray.scroll(button.item.key, event.angleDelta.y)
    }
}
