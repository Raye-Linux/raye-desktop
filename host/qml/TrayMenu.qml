// A program's own menu, in the rows of Raye's menus. A submenu takes the
// place of the menu, with a row to go back.
import QtQuick
import org.raye.desktop
import org.raye.shell

Item {
    id: menu

    property string key: ""
    property Item button: null
    // the submenus on the way here: { id, text }
    property var path: []
    property int wanted: -1 // the submenu asked for, -1 for none
    // The next level opens in the other window: the one just closed still
    // has its focus loss on the way, which would close it again.
    property PanelMenu shown: one
    readonly property bool opened: one.opened || two.opened

    function ask(key, button) {
        expect(key, button)
        Tray.askMenu(key, 0)
    }
    // a program with no window of its own answers a click with its menu
    function expect(key, button) {
        menu.key = key
        menu.button = button
        path = []
        wanted = 0
    }

    function enter(row) {
        path = path.concat([row])
        wanted = row.id
        Tray.askMenu(key, wanted)
    }
    function back() {
        path = path.slice(0, -1)
        wanted = path.length > 0 ? path[path.length - 1].id : 0
        Tray.askMenu(key, wanted)
    }

    Connections {
        target: Tray
        function onMenuReady(key, parent, rows) {
            // a slow program's menu must not open over another's
            if (key !== menu.key || parent !== menu.wanted || !menu.button || rows.length === 0)
                return
            menu.wanted = -1
            menu.fill(rows)
        }
    }

    function fill(rows) {
        shown.close()
        shown = shown === one ? two : one
        shown.clear()
        if (path.length > 0) {
            const up = rowItem.createObject(null, { text: path[path.length - 1].text, "icon.name": "go-previous" })
            up.triggered.connect(back)
            shown.addItem(up)
            shown.addItem(line.createObject(null))
        }
        for (const r of rows) {
            if (r.separator) {
                shown.addItem(line.createObject(null))
                continue
            }
            const item = rowItem.createObject(null, {
                text: r.submenu ? r.text + "  ›" : r.text, enabled: r.enabled, "icon.name": r.icon,
                checkable: r.toggle !== "", checked: r.checked
            })
            item.triggered.connect(() => r.submenu ? menu.enter(r) : Tray.click(menu.key, r.id))
            shown.addItem(item)
        }
        shown.open(button)
    }

    PanelMenu { id: one }
    PanelMenu { id: two }
    Component { id: rowItem; RayeMenuItem {} }
    Component { id: line; RayeMenuSeparator {} }
}
