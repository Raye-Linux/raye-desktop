// The icons behind the arrow of the taskbar, five to a row.
import QtQuick
import org.raye.desktop
import org.raye.shell

import "shelllogic.js" as Logic

Flyout {
    id: popup

    readonly property bool open: visible
    // where the arrow is, on the popup's own screen
    property point anchor
    property Item button: null
    signal menuWanted(string key, Item button)
    signal opened(string key, Item button)
    readonly property string hidden: Logic.trayInFlyout(Tray.items).map(i => i.key).join("\n")

    layerName: "raye-tray"
    title: i18nd("raye_desktop", "Hidden icons")
    content: card
    box: Qt.rect(card.x, card.y, card.width, card.height)
    onOutsideClicked: close()

    AcrylicSurface {
        id: card
        focus: true
        readonly property int padding: 8
        width: grid.width + 2 * padding
        height: grid.height + 2 * padding
        readonly property var at: BarEdge.place(ShellTokens.barEdge, { x: 0, y: 0, width: popup.spaceWidth, height: popup.spaceHeight },
                                                0, ShellTokens.flyoutGap, width, height, "anchor",
                                                { x: popup.anchor.x, y: popup.anchor.y, width: 0, height: 0 }, 8)
        x: at.x
        y: at.y
        focused: true
        Keys.onEscapePressed: popup.close()

        Grid {
            id: grid
            x: card.padding
            y: card.padding
            columns: Math.min(5, Math.max(1, icons.count))

            Repeater {
                id: icons
                model: popup.visible && popup.hidden !== "" ? popup.hidden.split("\n") : []
                delegate: TrayIcon {
                    required property string modelData
                    key: modelData
                    onTaskbar: false
                    focus: true
                    onOpened: key => popup.openedFrom(key)
                    // the menu opens over the arrow, once this is away
                    onMenuWanted: key => popup.leaveFor(key)
                }
                // the last program closed
                onCountChanged: if (count === 0 && popup.visible) popup.close()
            }
        }
    }

    function toggle(arrow) {
        if (visible) {
            close()
            return
        }
        button = arrow
        const p = arrow.mapToItem(null, arrow.width / 2, arrow.height / 2)
        anchor = Qt.point(p.x, p.y)
        visible = true
        requestActivate()
    }
    function close() { visible = false }
    function openedFrom(key) {
        close()
        opened(key, button)
    }
    // closing takes the icons away, with what they were doing: not from there
    function leaveFor(key) {
        close()
        menuWanted(key, button)
    }
}
